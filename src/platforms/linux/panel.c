// GTK handles input, display scaling and compositing. Only redraws initiated
// by the shared animation clock refresh the small, cached ARGB surface.
#include "pet.h"
#include <gtk/gtk.h>
#include <gdk/gdkwayland.h>
#include <dlfcn.h>
#include <string.h>

enum { SIZE = 192, RIGHT = 1, BOTTOM = 3, TOP_LAYER = 2 };
typedef struct {
    GtkWidget *window;
    cairo_surface_t *image;
    void *player;
    guint timer;
    int selected, scale, margin_x, margin_y;
    gboolean sleeping, pressed, moved, wayland;
    double press_x, press_y, root_x, root_y;
    int origin_x, origin_y;
    void (*margin)(GtkWindow *, int, int);
} Panel;
static Panel pet;

// Optional GTK Layer Shell ABI. Load only in a Wayland session, so X11 and
// GNOME users don't need a layer-shell library installed.
static void setup_layer(void) {
    if (!pet.wayland || g_getenv("POCKET_PALS_WINDOWED")) return;
    void *lib = dlopen("libgtk-layer-shell.so.0", RTLD_NOW | RTLD_LOCAL);
    if (!lib) return;
    gboolean (*supported)(void) = dlsym(lib, "gtk_layer_is_supported");
    void (*init)(GtkWindow *) = dlsym(lib, "gtk_layer_init_for_window");
    void (*layer)(GtkWindow *,int) = dlsym(lib, "gtk_layer_set_layer");
    void (*anchor)(GtkWindow *,int,gboolean) = dlsym(lib, "gtk_layer_set_anchor");
    void (*margin)(GtkWindow *,int,int) = dlsym(lib, "gtk_layer_set_margin");
    if (!supported || !init || !layer || !anchor || !margin || !supported()) return;
    GtkWindow *w = GTK_WINDOW(pet.window);
    init(w);
    layer(w, TOP_LAYER);
    anchor(w, RIGHT, TRUE);
    anchor(w, BOTTOM, TRUE);
    pet.margin = margin;
}

static GdkRectangle workarea(void) {
    GdkDisplay *display = gtk_widget_get_display(pet.window);
    GdkMonitor *monitor = gdk_display_get_primary_monitor(display);
    if (gtk_widget_get_realized(pet.window))
        monitor = gdk_display_get_monitor_at_window(display, gtk_widget_get_window(pet.window));
    if (!monitor) monitor = gdk_display_get_monitor(display,0);
    GdkRectangle area = {0,0,SIZE,SIZE};
    if (monitor) gdk_monitor_get_workarea(monitor,&area);
    return area;
}
static void place_layer(int x, int y) {
    GdkRectangle a = workarea();
    pet.margin_x = CLAMP(x,0,MAX(0,a.width-SIZE));
    pet.margin_y = CLAMP(y,0,MAX(0,a.height-SIZE));
    pet.margin(GTK_WINDOW(pet.window),RIGHT,pet.margin_x);
    pet.margin(GTK_WINDOW(pet.window),BOTTOM,pet.margin_y);
    gtk_widget_queue_draw(pet.window);
}
static void home(void) {
    if (pet.margin) place_layer(20,8);
    else if (!pet.wayland) {
        GdkRectangle a = workarea();
        gtk_window_move(GTK_WINDOW(pet.window),a.x+MAX(0,a.width-SIZE-20),a.y+MAX(0,a.height-SIZE-8));
    }
}
static gboolean draw(GtkWidget *w, cairo_t *cr, gpointer unused) {
    (void)w; (void)unused;
    cairo_set_operator(cr,CAIRO_OPERATOR_SOURCE);
    cairo_set_source_surface(cr,pet.image,0,0);
    cairo_paint(cr);
    return TRUE;
}
static gboolean tick(gpointer data);
static void update(int event) {
    if (pet.timer) { g_source_remove(pet.timer); pet.timer = 0; }
    double delay = pp_frame(pet.player,event,pet.selected);
    cairo_surface_flush(pet.image);
    size_t bytes = (size_t)cairo_image_surface_get_stride(pet.image) * SIZE * pet.scale;
    memcpy(cairo_image_surface_get_data(pet.image), pp_pixels(pet.player), bytes);
    cairo_surface_mark_dirty(pet.image);
    // Clicks outside the pet go straight to the underlying application.
    if (!pet.pressed) {
        cairo_region_t *input = gdk_cairo_region_create_from_surface(pet.image);
        gtk_widget_input_shape_combine_region(pet.window,input);
        if (!pet.wayland && !gdk_screen_is_composited(gtk_widget_get_screen(pet.window)))
            gtk_widget_shape_combine_region(pet.window,input);
        cairo_region_destroy(input);
    }
    gtk_widget_queue_draw(pet.window);
    if (delay>0) pet.timer = g_timeout_add(MAX(1,(guint)(delay*1000+0.5)),tick,NULL);
}
static gboolean tick(gpointer unused) {
    (void)unused;
    pet.timer = 0;
    update(PP_TICK);
    return G_SOURCE_REMOVE;
}
static void activate(GtkMenuItem *item, gpointer data) {
    (void)item;
    int index = GPOINTER_TO_INT(data);
    if (index>=0) {pet.selected=index; update(PP_SELECT);}
    else if (index==-1) {pet.sleeping=!pet.sleeping; update(pet.sleeping?PP_NAP:PP_WAKE);}
    else if (index==-2) home();
    else if (index==-3) gtk_main_quit();
}
static void add(GtkWidget *menu, const char *text, int action) {
    GtkWidget *item = gtk_menu_item_new_with_label(text);
    g_signal_connect(item,"activate",G_CALLBACK(activate),GINT_TO_POINTER(action));
    gtk_menu_shell_append(GTK_MENU_SHELL(menu),item);
}
static void popup(GdkEventButton *event) {
    GtkWidget *menu = gtk_menu_new();
    gtk_menu_attach_to_widget(GTK_MENU(menu),pet.window,NULL);
    for (int i=0; pp_name(pet.player,i); ++i) {
        char *name=g_strdup_printf("%s%s",i==pet.selected?"✓  ":"     ",pp_name(pet.player,i));
        add(menu,name,i);
        g_free(name);
    }
    gtk_menu_shell_append(GTK_MENU_SHELL(menu),gtk_separator_menu_item_new());
    add(menu,pet.sleeping?"Wake up":"Take a nap",-1);
    if (!pet.wayland || pet.margin) add(menu,"Return to corner",-2);
    add(menu,"Quit Pocket Pals",-3);
    g_signal_connect_swapped(menu,"selection-done",G_CALLBACK(gtk_widget_destroy),menu);
    gtk_widget_show_all(menu);
    gtk_menu_popup_at_pointer(GTK_MENU(menu),(GdkEvent*)event);
}
static gboolean press(GtkWidget *w,GdkEventButton *e,gpointer unused) {
    (void)unused;
    if (e->type!=GDK_BUTTON_PRESS) return TRUE;
    if (e->button==3) {popup(e);return TRUE;}
    if (e->button!=1) return FALSE;
    pet.pressed=TRUE;pet.moved=FALSE;
    pet.press_x=e->x;pet.press_y=e->y;
    pet.root_x=e->x_root;pet.root_y=e->y_root;
    if (pet.margin) {pet.origin_x=pet.margin_x;pet.origin_y=pet.margin_y;}
    else if (!pet.wayland) gtk_window_get_position(GTK_WINDOW(w),&pet.origin_x,&pet.origin_y);
    return TRUE;
}
static gboolean drag(GtkWidget *w,GdkEventMotion *e,gpointer unused) {
    (void)unused;
    if (!pet.pressed) return FALSE;
    if (!pet.moved && !gtk_drag_check_threshold(w,pet.press_x,pet.press_y,e->x,e->y)) return TRUE;
    pet.moved=TRUE;
    if (pet.margin) {
        // Sway reports motion in the coordinate space of the original
        // pointer grab. Applying the full delta repeatedly causes overshoot.
        place_layer(pet.origin_x+pet.press_x-e->x,pet.origin_y+pet.press_y-e->y);
    } else if (pet.wayland) {
        pet.pressed=FALSE;
        gtk_window_begin_move_drag(GTK_WINDOW(w),1,e->x_root,e->y_root,e->time);
    } else {
        gtk_window_move(GTK_WINDOW(w),pet.origin_x+e->x_root-pet.root_x,pet.origin_y+e->y_root-pet.root_y);
    }
    return TRUE;
}
static gboolean release(GtkWidget *w,GdkEventButton *e,gpointer unused) {
    (void)unused;
    if (e->button!=1 || !pet.pressed) return FALSE;
    pet.pressed=FALSE;
    if (!pet.moved) {pet.sleeping=FALSE;update(PP_HOP);}
    else if (pet.margin) place_layer(pet.origin_x+pet.press_x-e->x,pet.origin_y+pet.press_y-e->y);
    else if (!pet.wayland) {
        // Keep the center reachable when a drag ends at a screen edge.
        GdkRectangle area=workarea();
        int x,y;
        gtk_window_get_position(GTK_WINDOW(w),&x,&y);
        gtk_window_move(GTK_WINDOW(w),CLAMP(x,area.x-SIZE/4,area.x+area.width-3*SIZE/4),
            CLAMP(y,area.y-SIZE/4,area.y+area.height-3*SIZE/4));
    }
    return TRUE;
}

int pp_run(void) {
    g_set_prgname("pocket-pals");
    if (!gtk_init_check(NULL,NULL)) {
        g_printerr("Pocket Pals needs an X11 or Wayland graphical session. Use --preview FILE.png for a headless render.\n");
        return 1;
    }
    pet.window=gtk_window_new(GTK_WINDOW_TOPLEVEL);
    GtkWindow *w=GTK_WINDOW(pet.window);
    gtk_window_set_title(w,"Pocket Pals");
    gtk_window_set_decorated(w,FALSE);
    gtk_window_set_resizable(w,FALSE);
    gtk_widget_set_size_request(pet.window,SIZE,SIZE);
    gtk_widget_set_app_paintable(pet.window,TRUE);
    GdkVisual *visual=gdk_screen_get_rgba_visual(gtk_widget_get_screen(pet.window));
    if (visual) gtk_widget_set_visual(pet.window,visual);
    pet.wayland=GDK_IS_WAYLAND_DISPLAY(gtk_widget_get_display(pet.window));
    setup_layer();
    if (!pet.wayland) {
        gtk_window_set_keep_above(w,TRUE);
        gtk_window_set_accept_focus(w,FALSE);
        gtk_window_set_skip_taskbar_hint(w,TRUE);
        gtk_window_set_type_hint(w,GDK_WINDOW_TYPE_HINT_UTILITY);
    }
    g_printerr("Pocket Pals: %s\n",pet.margin?"Wayland layer shell":pet.wayland?"Wayland regular window":"X11");
    gtk_widget_add_events(pet.window,GDK_BUTTON_PRESS_MASK|GDK_BUTTON_RELEASE_MASK|GDK_BUTTON1_MOTION_MASK);
    g_signal_connect(pet.window,"draw",G_CALLBACK(draw),NULL);
    g_signal_connect(pet.window,"button-press-event",G_CALLBACK(press),NULL);
    g_signal_connect(pet.window,"motion-notify-event",G_CALLBACK(drag),NULL);
    g_signal_connect(pet.window,"button-release-event",G_CALLBACK(release),NULL);
    g_signal_connect(pet.window,"destroy",G_CALLBACK(gtk_main_quit),NULL);
    home();
    gtk_widget_realize(pet.window);
    pet.scale=CLAMP(gtk_widget_get_scale_factor(pet.window),1,2);
    int pixels=SIZE*pet.scale;
    pet.player=pp_start(NULL,pixels);
    if (!pet.player) return 1;
    pet.image=cairo_image_surface_create(CAIRO_FORMAT_ARGB32,pixels,pixels);
    cairo_surface_set_device_scale(pet.image,pet.scale,pet.scale);
    update(PP_TICK);
    gtk_widget_show(pet.window);
    gtk_main();
    if (pet.timer) g_source_remove(pet.timer);
    cairo_surface_destroy(pet.image);
    pp_stop(pet.player);
    return 0;
}
