/*
 * Tiny X11 input helper for the ChipComposer native A1 probe procedure.
 * Test-only external tool; not linked into ChipComposer.
 *
 * Under the reference KDE Wayland/XWayland session, XTestFakeKeyEvent and
 * XTestFakeMotionEvent return true but do not update the server keyboard state
 * or move the pointer. This helper therefore delivers synthetic X11 key and
 * pointer events directly to the currently focused X11 client with XSendEvent,
 * which still exercises winit/egui's real X11 event loop, focus state, and
 * logical/physical key translation. Native focus loss/return comes from KWin.
 *
 * Build:
 *   cc -O2 -o /tmp/chipcomposer-a1-xtest this_file.c -lX11
 */
#include <X11/Xlib.h>
#include <X11/keysym.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int ignore_x_error(Display *dpy, XErrorEvent *event) {
    (void)dpy;
    (void)event;
    return 0;
}

static Display *open_display(void) {
    Display *dpy = XOpenDisplay(NULL);
    if (!dpy) {
        fprintf(stderr, "a1_input: cannot open DISPLAY\n");
        exit(1);
    }
    XSetErrorHandler(ignore_x_error);
    return dpy;
}

static Window find_by_title(Display *dpy, Window window, const char *title) {
    char *name = NULL;
    if (XFetchName(dpy, window, &name) && name) {
        int matches = strcmp(name, title) == 0;
        XFree(name);
        if (matches) return window;
    }
    Atom net_name = XInternAtom(dpy, "_NET_WM_NAME", False);
    Atom utf8 = XInternAtom(dpy, "UTF8_STRING", False);
    Atom actual_type = None;
    int actual_format = 0;
    unsigned long nitems = 0, after = 0;
    unsigned char *data = NULL;
    if (XGetWindowProperty(dpy, window, net_name, 0, 1024, False, utf8,
                           &actual_type, &actual_format, &nitems, &after,
                           &data) == Success && data) {
        int matches = strlen(title) == nitems &&
                      strncmp((const char *)data, title, nitems) == 0;
        XFree(data);
        if (matches) return window;
    }
    Window root = 0, parent = 0, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(dpy, window, &root, &parent, &children, &count)) return 0;
    Window found = 0;
    for (unsigned int i = 0; i < count && !found; i++) {
        found = find_by_title(dpy, children[i], title);
    }
    if (children) XFree(children);
    return found;
}

static Window require_window(Display *dpy, const char *title) {
    Window found = find_by_title(dpy, DefaultRootWindow(dpy), title);
    if (!found) {
        fprintf(stderr, "a1_input: window %s not found\n", title);
        exit(1);
    }
    return found;
}

static Window receiver_window(Display *dpy) {
    Window focus = 0;
    int revert = 0;
    XGetInputFocus(dpy, &focus, &revert);
    if (focus == None || focus == PointerRoot) {
        fprintf(stderr, "a1_input: no focused X11 window\n");
        exit(1);
    }
    Window root = DefaultRootWindow(dpy);
    if (focus == root) {
        fprintf(stderr, "a1_input: root window is focused\n");
        exit(1);
    }
    return focus;
}

static unsigned int modifier_mask(Display *dpy, KeyCode keycode) {
    XModifierKeymap *map = XGetModifierMapping(dpy);
    if (!map) return 0;
    unsigned int mask = 0;
    for (int mod = 0; mod < 8; mod++) {
        for (int j = 0; j < map->max_keypermod; j++) {
            if (map->modifiermap[mod * map->max_keypermod + j] == keycode) {
                mask |= 1u << mod;
            }
        }
    }
    XFreeModifiermap(map);
    return mask;
}

static void send_key(Display *dpy, KeyCode keycode, int press,
                     unsigned int state, int delay_ms) {
    Window target = receiver_window(dpy);
    Window root = DefaultRootWindow(dpy);
    XKeyEvent event;
    memset(&event, 0, sizeof(event));
    event.type = press ? KeyPress : KeyRelease;
    event.display = dpy;
    event.window = target;
    event.root = root;
    event.subwindow = None;
    event.time = CurrentTime;
    event.x = 10;
    event.y = 10;
    event.x_root = 10;
    event.y_root = 10;
    event.same_screen = True;
    event.keycode = keycode;
    event.state = state;
    XSendEvent(dpy, target, True, press ? KeyPressMask : KeyReleaseMask,
               (XEvent *)&event);
    XSync(dpy, False);
    if (delay_ms > 0) usleep((useconds_t)delay_ms * 1000);
}

static void send_pointer_motion(Display *dpy, Window target, int root_x,
                                int root_y, unsigned int state) {
    int local_x = root_x, local_y = root_y;
    Window child = 0;
    XTranslateCoordinates(dpy, DefaultRootWindow(dpy), target, root_x, root_y,
                          &local_x, &local_y, &child);
    XMotionEvent event;
    memset(&event, 0, sizeof(event));
    event.type = MotionNotify;
    event.display = dpy;
    event.window = target;
    event.root = DefaultRootWindow(dpy);
    event.subwindow = None;
    event.time = CurrentTime;
    event.x = local_x;
    event.y = local_y;
    event.x_root = root_x;
    event.y_root = root_y;
    event.same_screen = True;
    event.state = state;
    XSendEvent(dpy, target, True, PointerMotionMask, (XEvent *)&event);
    XSync(dpy, False);
    usleep(30000);
}

static void send_button(Display *dpy, Window target, int press,
                        unsigned int state, int root_x, int root_y) {
    int local_x = root_x, local_y = root_y;
    Window child = 0;
    XTranslateCoordinates(dpy, DefaultRootWindow(dpy), target, root_x, root_y,
                          &local_x, &local_y, &child);
    XButtonEvent event;
    memset(&event, 0, sizeof(event));
    event.type = press ? ButtonPress : ButtonRelease;
    event.display = dpy;
    event.window = target;
    event.root = DefaultRootWindow(dpy);
    event.subwindow = None;
    event.time = CurrentTime;
    event.x = local_x;
    event.y = local_y;
    event.x_root = root_x;
    event.y_root = root_y;
    event.same_screen = True;
    event.state = state;
    event.button = Button1;
    XSendEvent(dpy, target, True, press ? ButtonPressMask : ButtonReleaseMask,
               (XEvent *)&event);
    XSync(dpy, False);
    usleep(30000);
}

int main(int argc, char **argv) {
    if (argc < 2) {
        fprintf(stderr,
                "usage: a1_xtest rect <title>|focus <title>|minimize <title>|restore <title>|"
                "key <keysym> tap|down|up|keycode <n> tap|down|up|"
                "combo <mod>... <keysym>|"
                "move <x> <y>|click <x> <y>|drag <x1> <y1> <x2> <y2> <steps> <step_ms>\n");
        return 2;
    }
    Display *dpy = open_display();
    if (strcmp(argv[1], "rect") == 0 && argc == 3) {
        Window win = require_window(dpy, argv[2]);
        XWindowAttributes attr;
        if (!XGetWindowAttributes(dpy, win, &attr)) {
            fprintf(stderr, "a1_input: cannot get window attributes\n");
            return 1;
        }
        int x = 0, y = 0;
        Window child = 0;
        XTranslateCoordinates(dpy, win, DefaultRootWindow(dpy), 0, 0, &x, &y,
                              &child);
        printf("%lu %d %d %d %d\n", (unsigned long)win, x, y, attr.width,
               attr.height);
    } else if ((strcmp(argv[1], "focus") == 0 || strcmp(argv[1], "restore") == 0) &&
               argc == 3) {
        Window win = require_window(dpy, argv[2]);
        if (strcmp(argv[1], "restore") == 0) {
            XMapRaised(dpy, win);
            XSync(dpy, False);
            usleep(50000);
        }
        XEvent event;
        memset(&event, 0, sizeof(event));
        event.xclient.type = ClientMessage;
        event.xclient.window = win;
        event.xclient.message_type = XInternAtom(dpy, "_NET_ACTIVE_WINDOW", False);
        event.xclient.format = 32;
        event.xclient.data.l[0] = 2;
        event.xclient.data.l[1] = CurrentTime;
        XSendEvent(dpy, DefaultRootWindow(dpy), False,
                   SubstructureRedirectMask | SubstructureNotifyMask, &event);
        XRaiseWindow(dpy, win);
        XSetInputFocus(dpy, win, RevertToParent, CurrentTime);
        XSync(dpy, False);
        usleep(50000);
    } else if (strcmp(argv[1], "minimize") == 0 && argc == 3) {
        Window win = require_window(dpy, argv[2]);
        XIconifyWindow(dpy, win, DefaultScreen(dpy));
        XSync(dpy, False);
        usleep(50000);
    } else if (strcmp(argv[1], "key") == 0 && argc == 4) {
        KeySym sym = XStringToKeysym(argv[2]);
        KeyCode code = XKeysymToKeycode(dpy, sym);
        if (sym == NoSymbol || code == 0) {
            fprintf(stderr, "a1_input: unknown keysym %s\n", argv[2]);
            return 1;
        }
        if (strcmp(argv[3], "tap") == 0) {
            send_key(dpy, code, 1, 0, 30);
            send_key(dpy, code, 0, 0, 30);
        } else if (strcmp(argv[3], "down") == 0) {
            send_key(dpy, code, 1, 0, 30);
        } else if (strcmp(argv[3], "up") == 0) {
            send_key(dpy, code, 0, 0, 30);
        } else {
            fprintf(stderr, "a1_input: unknown key action %s\n", argv[3]);
            return 2;
        }
    } else if (strcmp(argv[1], "keycode") == 0 && argc == 4) {
        int code = atoi(argv[2]);
        if (code <= 0 || code > 255) {
            fprintf(stderr, "a1_input: invalid keycode %s\n", argv[2]);
            return 2;
        }
        if (strcmp(argv[3], "tap") == 0) {
            send_key(dpy, (KeyCode)code, 1, 0, 30);
            send_key(dpy, (KeyCode)code, 0, 0, 30);
        } else if (strcmp(argv[3], "down") == 0) {
            send_key(dpy, (KeyCode)code, 1, 0, 30);
        } else if (strcmp(argv[3], "up") == 0) {
            send_key(dpy, (KeyCode)code, 0, 0, 30);
        } else {
            fprintf(stderr, "a1_input: unknown keycode action %s\n", argv[3]);
            return 2;
        }
    } else if (strcmp(argv[1], "combo") == 0 && argc >= 4) {
        int count = argc - 3;
        if (count > 8) {
            fprintf(stderr, "a1_input: too many modifiers\n");
            return 2;
        }
        KeyCode mods[8];
        unsigned int state = 0;
        for (int i = 0; i < count; i++) {
            KeySym sym = XStringToKeysym(argv[2 + i]);
            mods[i] = XKeysymToKeycode(dpy, sym);
            if (sym == NoSymbol || mods[i] == 0) {
                fprintf(stderr, "a1_input: bad modifier %s\n", argv[2 + i]);
                return 2;
            }
            state |= modifier_mask(dpy, mods[i]);
        }
        for (int i = 0; i < count; i++) {
            send_key(dpy, mods[i], 1, state & ~modifier_mask(dpy, mods[i]), 20);
        }
        KeySym key_sym = XStringToKeysym(argv[argc - 1]);
        KeyCode key_code = XKeysymToKeycode(dpy, key_sym);
        if (key_sym == NoSymbol || key_code == 0) {
            fprintf(stderr, "a1_input: unknown key %s\n", argv[argc - 1]);
            return 1;
        }
        send_key(dpy, key_code, 1, state, 30);
        send_key(dpy, key_code, 0, state, 30);
        for (int i = count - 1; i >= 0; i--) {
            state &= ~modifier_mask(dpy, mods[i]);
            send_key(dpy, mods[i], 0, state, 20);
        }
    } else if (strcmp(argv[1], "move") == 0 && argc == 4) {
        Window target = receiver_window(dpy);
        send_pointer_motion(dpy, target, atoi(argv[2]), atoi(argv[3]), 0);
    } else if (strcmp(argv[1], "click") == 0 && argc == 4) {
        Window target = receiver_window(dpy);
        int x = atoi(argv[2]), y = atoi(argv[3]);
        send_pointer_motion(dpy, target, x, y, 0);
        send_button(dpy, target, 1, Button1Mask, x, y);
        send_button(dpy, target, 0, 0, x, y);
    } else if (strcmp(argv[1], "drag") == 0 && argc == 8) {
        Window target = receiver_window(dpy);
        int x1 = atoi(argv[2]), y1 = atoi(argv[3]);
        int x2 = atoi(argv[4]), y2 = atoi(argv[5]);
        int steps = atoi(argv[6]);
        int step_ms = atoi(argv[7]);
        if (steps < 1) steps = 1;
        send_pointer_motion(dpy, target, x1, y1, 0);
        send_button(dpy, target, 1, Button1Mask, x1, y1);
        for (int i = 1; i <= steps; i++) {
            int x = x1 + (x2 - x1) * i / steps;
            int y = y1 + (y2 - y1) * i / steps;
            send_pointer_motion(dpy, target, x, y, Button1Mask);
            if (step_ms > 0) usleep((useconds_t)step_ms * 1000);
        }
        send_button(dpy, target, 0, Button1Mask, x2, y2);
    } else {
        fprintf(stderr, "a1_input: invalid arguments\n");
        return 2;
    }
    XCloseDisplay(dpy);
    return 0;
}
