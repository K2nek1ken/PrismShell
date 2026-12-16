#pragma once
#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>
#include <wayland-util.h>
struct wlr_fbox { double x, y, width, height; };
struct wlr_box { int x, y, width, height; };
struct wlr_buffer_impl;
struct wlr_buffer { const struct wlr_buffer_impl *impl; int width, height; int locks; };
struct wlr_buffer_impl {
	void (*destroy)(struct wlr_buffer *);
	bool (*begin_data_ptr_access)(struct wlr_buffer *, uint32_t, void **, uint32_t *, size_t *);
	void (*end_data_ptr_access)(struct wlr_buffer *);
};
#define WLR_BUFFER_DATA_PTR_ACCESS_WRITE 2
void wlr_buffer_init(struct wlr_buffer *b, const struct wlr_buffer_impl *impl, int w, int h);
void wlr_buffer_drop(struct wlr_buffer *b);
struct wlr_scene_node { struct wl_list link; struct wlr_scene_tree *parent; bool enabled; int x, y; int type; void *data; };
struct wlr_scene_tree { struct wlr_scene_node node; struct wl_list children; };
struct wlr_scene_buffer { struct wlr_scene_node node; struct wlr_buffer *buffer; struct wlr_fbox src; int dw, dh; float opacity; };
struct wlr_scene_tree *wlr_scene_tree_create(struct wlr_scene_tree *parent);
struct wlr_scene_buffer *wlr_scene_buffer_create(struct wlr_scene_tree *parent, struct wlr_buffer *b);
void wlr_scene_node_lower_to_bottom(struct wlr_scene_node *n);
void wlr_scene_node_raise_to_top(struct wlr_scene_node *n);
void wlr_scene_node_reparent(struct wlr_scene_node *n, struct wlr_scene_tree *parent);
struct wlr_scene_optimized_blur { int dirty; };
void wlr_scene_optimized_blur_mark_dirty(struct wlr_scene_optimized_blur *b);
void wlr_scene_node_set_enabled(struct wlr_scene_node *n, bool e);
void wlr_scene_node_set_position(struct wlr_scene_node *n, int x, int y);
void wlr_scene_node_destroy(struct wlr_scene_node *n);
void wlr_scene_buffer_set_buffer(struct wlr_scene_buffer *b, struct wlr_buffer *buf);
void wlr_scene_buffer_set_source_box(struct wlr_scene_buffer *b, const struct wlr_fbox *box);
void wlr_scene_buffer_set_dest_size(struct wlr_scene_buffer *b, int w, int h);
void wlr_scene_buffer_set_opacity(struct wlr_scene_buffer *b, float o);
struct wl_event_source; struct wl_event_loop;
typedef int (*wl_event_loop_timer_func_t)(void *data);
struct wl_event_source *wl_event_loop_add_timer(struct wl_event_loop *l, wl_event_loop_timer_func_t f, void *d);
int wl_event_source_timer_update(struct wl_event_source *s, int ms);
struct wlr_output { bool enabled; float scale; };
typedef struct Monitor Monitor;
typedef struct Client Client;
struct Monitor { struct wlr_scene_optimized_blur *blur; struct wl_list link; struct wlr_output *wlr_output; void *scene_output; struct wlr_box m; int isoverview; uint32_t tagset[2]; int seltags; };
struct Client { struct wl_list link; Monitor *mon; bool isminimized, iskilling, isfullscreen, isglobal, isunglobal, no_blur; uint32_t tags; const char *appid; };
#define VISIBLEON(C, M) ((C) && (M) && (C)->mon == (M) && !(C)->isminimized && (((C)->tags & (M)->tagset[(M)->seltags]) || (C)->isglobal || (C)->isunglobal))
const char *client_get_appid(Client *c);
enum { LyrBg, LyrBlur, LyrBottom, LyrTile, LyrMaximize, LyrFloat, LyrTop, NUM_LAYERS };
enum { XDGShell, LayerShell, X11, Snapshot };
struct Server { struct wl_list monitors, clients; struct wlr_scene_tree *layers[NUM_LAYERS]; struct wl_event_loop *event_loop; int32_t session_locked; };
extern struct Server server;
typedef struct { int32_t prism_particles, prism_particles_count, prism_particles_size, prism_particles_size_var, prism_particles_opacity,
  prism_particles_speed, prism_particles_spin, prism_particles_sway, prism_particles_fps, prism_particles_pause_windows; uint32_t prism_particles_colors[3]; int32_t prism_particles_over_windows, blur, blur_optimized; } Config;
extern Config config;
typedef struct MangoSceneNode { uint32_t type; void *owner; bool ignore_hit; } MangoSceneNode;
MangoSceneNode *mango_scene_node_set(struct wlr_scene_node *node, uint32_t type, void *owner);
void mango_scene_node_set_ignore_hit(struct wlr_scene_node *node, bool ignore_hit);
