-- Project-owned MesenCE Lua adapter for the M2 CPU-emitted base-APU probe.
--
-- Requires MesenCE 2.2.1 (external executable; GPL-3.0) with:
--   --debug.scriptWindow.allowIoOsAccess=true
--   --nes.enableCpuTestMode=true
-- and the environment variables documented in README.md:
--   M2_MESENCE_TRACE_OUT, M2_MESENCE_ADAPTER_SHA256,
--   M2_MESENCE_SETTINGS_SHA256, M2_MESENCE_ROM_SHA256
--
-- Writes deterministic JSONL to M2_MESENCE_TRACE_OUT. Writes/checkpoints are
-- captured from normal CPU callbacks. At marker writes to $00F0 the adapter
-- performs the verified catch-up route:
--   emu.read(0x4015, emu.memType.nesDebug) then emu.getState()
-- so getState() observes APU state caught up to the CPU cycle. CPU reads of
-- $4015/$4018..$401A are recorded from normal CPU read callbacks.

local trace_path = os.getenv("M2_MESENCE_TRACE_OUT")
if not trace_path or trace_path == "" then
  error("M2_MESENCE_TRACE_OUT must be set")
end

local function env_required(name)
  local value = os.getenv(name)
  if not value or value == "" then
    error(name .. " must be set")
  end
  return value
end

local adapter_sha256 = env_required("M2_MESENCE_ADAPTER_SHA256")
local settings_sha256 = env_required("M2_MESENCE_SETTINGS_SHA256")
local rom_sha256 = env_required("M2_MESENCE_ROM_SHA256")

local MARKER_ADDRESS = 0x00F0
local FINAL_MARKER = 9

local out = assert(io.open(trace_path, "w"))
local seq = 0
local write_count = 0
local read_count = 0
local checkpoint_count = 0
local irq_seen = false
local nmi_seen = false
local header_written = false
local pending_lines = {}
local marker_sequence_ok = true
local last_marker = -1
local stopped = false

local function header_body(st)
  return string.format(
    '"type":"header","schema":"chipcomposer-m2-mesence-probe-trace-v1",'
      .. '"tool":"MesenCE","mesence_version":"2.2.1",'
      .. '"mesence_source_commit":"20ba206cef5ba207c21203176d02cb9f43dda9fb",'
      .. '"mesence_source_archive_sha256":"10ee4c0e7aa7db25764d05276fd27f80512d1b648eaf886dbed068f90f191395",'
      .. '"mesence_linux_release_zip_sha256":"c88ff4d251b407515c43d3332d641927655cd69fb538996b6a21da4509dbb58f",'
      .. '"mesence_binary_sha256":"64bc63dc04ae9dfe78fc6089155d5321b68fd4e5198b3c973a80532a8e285334",'
      .. '"adapter":"mesence-lua-probe-v1","adapter_sha256":"%s",'
      .. '"settings_file":"settings.json","settings_sha256":"%s",'
      .. '"rom_file":"m2_mesence_probe_v1.nes","rom_sha256":"%s",'
      .. '"region":"%s","clock_rate":%d,"console_type":"%s",'
      .. '"catch_up_path":"emu.read(0x4015, emu.memType.nesDebug) then emu.getState()",'
      .. '"marker_address":240,"final_marker":%d,'
      .. '"read_scope":[16405,16408,16409,16410],'
      .. '"write_scope":[16384,16407]',
    adapter_sha256,
    settings_sha256,
    rom_sha256,
    tostring(st["region"]),
    st["clockRate"],
    tostring(st["consoleType"]),
    FINAL_MARKER
  )
end

local function emit_body(body)
  seq = seq + 1
  out:write('{"seq":')
  out:write(seq)
  out:write(',')
  out:write(body)
  out:write("}\n")
end

local function flush_pending(lines)
  for _, body in ipairs(lines) do
    emit_body(body)
  end
end

local function emit_or_buffer(body)
  if header_written then
    emit_body(body)
  else
    table.insert(pending_lines, body)
  end
end

local function state_bool(st, key)
  return st[key] and "true" or "false"
end

local function json_bool(value)
  return value and "true" or "false"
end

local function checkpoint_body(st, marker_value, status, cpu_cycle, master_clock)
  -- Preserve the raw MesenCE state keys that map to the shared digital
  -- surfaces; internal fields remain visible for provenance/audit.
  local p1 = string.format(
    '"pulse1":{"duty":%d,"dutyPos":%d,"realPeriod":%d,"timer.timer":%d,"timer.period":%d,"timer.lastOutput":%d,'
      .. '"envelope.constantVolume":%s,"envelope.volume":%d,"envelope.start":%s,"envelope.counter":%d,'
      .. '"envelope.lengthCounter.counter":%d,"envelope.lengthCounter.enabled":%s,"envelope.lengthCounter.halt":%s,'
      .. '"sweepEnabled":%s,"sweepPeriod":%d,"sweepNegate":%s,"sweepShift":%d,"reloadSweep":%s,"sweepDivider":%d,"sweepTargetPeriod":%d}',
    st["apu.square1.duty"], st["apu.square1.dutyPos"], st["apu.square1.realPeriod"],
    st["apu.square1.timer.timer"], st["apu.square1.timer.period"], st["apu.square1.timer.lastOutput"],
    state_bool(st, "apu.square1.envelope.constantVolume"), st["apu.square1.envelope.volume"],
    state_bool(st, "apu.square1.envelope.start"), st["apu.square1.envelope.counter"],
    st["apu.square1.envelope.lengthCounter.counter"],
    state_bool(st, "apu.square1.envelope.lengthCounter.enabled"),
    state_bool(st, "apu.square1.envelope.lengthCounter.halt"),
    state_bool(st, "apu.square1.sweepEnabled"), st["apu.square1.sweepPeriod"],
    state_bool(st, "apu.square1.sweepNegate"), st["apu.square1.sweepShift"],
    state_bool(st, "apu.square1.reloadSweep"), st["apu.square1.sweepDivider"],
    st["apu.square1.sweepTargetPeriod"]
  )
  local p2 = string.format(
    '"pulse2":{"duty":%d,"dutyPos":%d,"realPeriod":%d,"timer.timer":%d,"timer.period":%d,"timer.lastOutput":%d,'
      .. '"envelope.constantVolume":%s,"envelope.volume":%d,"envelope.start":%s,"envelope.counter":%d,'
      .. '"envelope.lengthCounter.counter":%d,"envelope.lengthCounter.enabled":%s,"envelope.lengthCounter.halt":%s,'
      .. '"sweepEnabled":%s,"sweepPeriod":%d,"sweepNegate":%s,"sweepShift":%d,"reloadSweep":%s,"sweepDivider":%d,"sweepTargetPeriod":%d}',
    st["apu.square2.duty"], st["apu.square2.dutyPos"], st["apu.square2.realPeriod"],
    st["apu.square2.timer.timer"], st["apu.square2.timer.period"], st["apu.square2.timer.lastOutput"],
    state_bool(st, "apu.square2.envelope.constantVolume"), st["apu.square2.envelope.volume"],
    state_bool(st, "apu.square2.envelope.start"), st["apu.square2.envelope.counter"],
    st["apu.square2.envelope.lengthCounter.counter"],
    state_bool(st, "apu.square2.envelope.lengthCounter.enabled"),
    state_bool(st, "apu.square2.envelope.lengthCounter.halt"),
    state_bool(st, "apu.square2.sweepEnabled"), st["apu.square2.sweepPeriod"],
    state_bool(st, "apu.square2.sweepNegate"), st["apu.square2.sweepShift"],
    state_bool(st, "apu.square2.reloadSweep"), st["apu.square2.sweepDivider"],
    st["apu.square2.sweepTargetPeriod"]
  )
  local tri = string.format(
    '"triangle":{"timer.lastOutput":%d,"timer.period":%d,"timer.timer":%d,"sequencePosition":%d,'
      .. '"linearControlFlag":%s,"linearCounter":%d,"linearCounterReload":%d,"linearReloadFlag":%s,'
      .. '"lengthCounter.counter":%d,"lengthCounter.enabled":%s,"lengthCounter.halt":%s}',
    st["apu.triangle.timer.lastOutput"], st["apu.triangle.timer.period"], st["apu.triangle.timer.timer"],
    st["apu.triangle.sequencePosition"], state_bool(st, "apu.triangle.linearControlFlag"),
    st["apu.triangle.linearCounter"], st["apu.triangle.linearCounterReload"],
    state_bool(st, "apu.triangle.linearReloadFlag"), st["apu.triangle.lengthCounter.counter"],
    state_bool(st, "apu.triangle.lengthCounter.enabled"),
    state_bool(st, "apu.triangle.lengthCounter.halt")
  )
  local noise = string.format(
    '"noise":{"timer.lastOutput":%d,"timer.period":%d,"timer.timer":%d,"modeFlag":%s,"shiftRegister":%d,'
      .. '"envelope.constantVolume":%s,"envelope.volume":%d,"envelope.start":%s,"envelope.counter":%d,'
      .. '"envelope.lengthCounter.counter":%d,"envelope.lengthCounter.enabled":%s,"envelope.lengthCounter.halt":%s}',
    st["apu.noise.timer.lastOutput"], st["apu.noise.timer.period"], st["apu.noise.timer.timer"],
    state_bool(st, "apu.noise.modeFlag"), st["apu.noise.shiftRegister"],
    state_bool(st, "apu.noise.envelope.constantVolume"), st["apu.noise.envelope.volume"],
    state_bool(st, "apu.noise.envelope.start"), st["apu.noise.envelope.counter"],
    st["apu.noise.envelope.lengthCounter.counter"],
    state_bool(st, "apu.noise.envelope.lengthCounter.enabled"),
    state_bool(st, "apu.noise.envelope.lengthCounter.halt")
  )
  local dmc = string.format(
    '"dmc":{"outputLevel":%d,"timer.lastOutput":%d,"timer.period":%d,"timer.timer":%d,'
      .. '"bytesRemaining":%d,"sampleAddr":%d,"sampleLength":%d,"currentAddr":%d,'
      .. '"shiftRegister":%d,"bitsRemaining":%d,"silenceFlag":%s,"bufferEmpty":%s,"readBuffer":%d,'
      .. '"irqEnabled":%s,"loopFlag":%s,"needToRun":%s,"transferStartDelay":%d,"disableDelay":%d}',
    st["apu.dmc.outputLevel"], st["apu.dmc.timer.lastOutput"], st["apu.dmc.timer.period"],
    st["apu.dmc.timer.timer"], st["apu.dmc.bytesRemaining"], st["apu.dmc.sampleAddr"],
    st["apu.dmc.sampleLength"], st["apu.dmc.currentAddr"], st["apu.dmc.shiftRegister"],
    st["apu.dmc.bitsRemaining"], state_bool(st, "apu.dmc.silenceFlag"),
    state_bool(st, "apu.dmc.bufferEmpty"), st["apu.dmc.readBuffer"],
    state_bool(st, "apu.dmc.irqEnabled"), state_bool(st, "apu.dmc.loopFlag"),
    state_bool(st, "apu.dmc.needToRun"), st["apu.dmc.transferStartDelay"],
    st["apu.dmc.disableDelay"]
  )
  local frame = string.format(
    '"frame":{"previousCycle":%d,"currentStep":%d,"stepMode":%d,"inhibitIRQ":%s,'
      .. '"blockFrameCounterTick":%d,"writeDelayCounter":%d,"newValue":%d,"irqFlag":%s,"irqFlagClearClock":%d}',
    st["apu.frameCounter.previousCycle"], st["apu.frameCounter.currentStep"],
    st["apu.frameCounter.stepMode"], state_bool(st, "apu.frameCounter.inhibitIRQ"),
    st["apu.frameCounter.blockFrameCounterTick"], st["apu.frameCounter.writeDelayCounter"],
    st["apu.frameCounter.newValue"], state_bool(st, "apu.frameCounter.irqFlag"),
    st["apu.frameCounter.irqFlagClearClock"]
  )
  return string.format(
    '"type":"checkpoint","cpu_cycle":%d,"master_clock":%d,'
      .. '"marker_address":240,"marker_value":%d,"debug_peek_status":%d,'
      .. '"state_cpu_cycle":%d,"state_masterClock":%d,"state_frameCount":%d,'
      .. '"state_clockRate":%d,"state_region":"%s","state_consoleType":"%s",'
      .. '"cpu_pc":%d,%s,%s,%s,%s,%s,%s',
    cpu_cycle, master_clock, marker_value, status,
    st["cpu.cycleCount"], st["masterClock"], st["frameCount"],
    st["clockRate"], tostring(st["region"]), tostring(st["consoleType"]),
    st["cpu.pc"], p1, p2, tri, noise, dmc, frame
  )
end

local function handle_checkpoint(marker_value)
  -- Verified catch-up route: this debug read calls NesApu::PeekRam -> Run(),
  -- then getState() snapshots the caught-up state at the current CPU cycle.
  local status = emu.read(0x4015, emu.memType.nesDebug)
  local st = emu.getState()
  local cpu_cycle = emu.getCpuCycleCount()
  local master_clock = emu.getMasterClock()

  if not header_written then
    local lines = pending_lines
    pending_lines = {}
    emit_body(header_body(st))
    flush_pending(lines)
    header_written = true
  end

  if marker_value ~= last_marker + 1 then
    marker_sequence_ok = false
  end
  last_marker = marker_value
  checkpoint_count = checkpoint_count + 1
  emit_body(checkpoint_body(st, marker_value, status, cpu_cycle, master_clock))

  if marker_value == FINAL_MARKER and not stopped then
    emit_body(string.format(
      '"type":"summary","cpu_cycle":%d,"master_clock":%d,'
        .. '"write_count":%d,"read_count":%d,"checkpoint_count":%d,'
        .. '"marker_sequence_ok":%s,"write_scope":"$4000-$4017 CPU writes",'
        .. '"read_scope":"$4015 and $4018-$401A CPU reads",'
        .. '"irq_seen":%s,"nmi_seen":%s,"get_state_only_catch_up_used":false,'
        .. '"catch_up_path":"emu.read(0x4015, emu.memType.nesDebug) then emu.getState()",'
        .. '"trace_complete":true,"final_marker":%d,'
        .. '"final_region":"%s","final_clock_rate":%d,'
        .. '"final_state_cpu_cycle":%d,"final_state_masterClock":%d',
      cpu_cycle, master_clock,
      write_count, read_count, checkpoint_count,
      json_bool(marker_sequence_ok), json_bool(irq_seen), json_bool(nmi_seen),
      FINAL_MARKER, tostring(st["region"]), st["clockRate"],
      st["cpu.cycleCount"], st["masterClock"]
    ))
    out:flush()
    stopped = true
    emu.stop(0)
  end
end

emu.addMemoryCallback(function(address, value)
  local cpu_cycle = emu.getCpuCycleCount()
  local master_clock = emu.getMasterClock()
  write_count = write_count + 1
  emit_or_buffer(string.format(
    '"type":"write","cpu_cycle":%d,"master_clock":%d,"address":%d,"value":%d',
    cpu_cycle, master_clock, address, value
  ))
end, emu.callbackType.write, 0x4000, 0x4017, emu.memType.nesMemory, emu.cpuType.nes)

emu.addMemoryCallback(function(address, value)
  if (address >= 0x4015 and address <= 0x401A) and address ~= 0x4016 and address ~= 0x4017 then
    local cpu_cycle = emu.getCpuCycleCount()
    local master_clock = emu.getMasterClock()
    read_count = read_count + 1
    emit_or_buffer(string.format(
      '"type":"read","cpu_cycle":%d,"master_clock":%d,"address":%d,"value":%d',
      cpu_cycle, master_clock, address, value
    ))
  end
end, emu.callbackType.read, 0x4015, 0x401A, emu.memType.nesMemory, emu.cpuType.nes)

emu.addMemoryCallback(function(address, value)
  handle_checkpoint(value)
end, emu.callbackType.write, MARKER_ADDRESS, MARKER_ADDRESS, emu.memType.nesMemory, emu.cpuType.nes)

emu.addEventCallback(function()
  irq_seen = true
end, emu.eventType.irq)

emu.addEventCallback(function()
  nmi_seen = true
end, emu.eventType.nmi)
