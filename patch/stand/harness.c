/* test stand for mango's prism/particles.c: fake scene that records every
 * call, a fake clock, and a cairo compositor that draws what the scene holds */
#include "fake.h"
#include <cairo.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "mango/prism/particles.h"

struct Server server;
Config config;

/* ── clock ── */
static long long fake_ns = 1000000000LL;
int fake_clock_gettime(clockid_t id, struct timespec *ts) {
	(void)id;
	ts->tv_sec = fake_ns / 1000000000LL;
	ts->tv_nsec = fake_ns % 1000000000LL;
	return 0;
}

/* ── counters ── */
static long n_pos, n_buf, n_src, n_op, n_en;

/* ── buffers ── */
struct sprite_view { struct wlr_buffer base; cairo_surface_t *surface; };
void wlr_buffer_init(struct wlr_buffer *b, const struct wlr_buffer_impl *impl, int w, int h) {
	b->impl = impl; b->width = w; b->height = h; b->locks = 1;
}
static long live_buffers;
void wlr_buffer_drop(struct wlr_buffer *b) { live_buffers--; b->impl->destroy(b); }

/* ── scene ── */
static struct wl_list all_buffers; /* every scene buffer, for drawing */
struct rec { struct wl_list link; struct wlr_scene_buffer *b; };
struct wlr_scene_tree *wlr_scene_tree_create(struct wlr_scene_tree *parent) {
	struct wlr_scene_tree *t = calloc(1, sizeof(*t));
	wl_list_init(&t->children);
	t->node.enabled = true;
	t->node.parent = parent;
	if (parent) wl_list_insert(parent->children.prev, &t->node.link); else wl_list_init(&t->node.link);
	return t;
}
struct wlr_scene_buffer *wlr_scene_buffer_create(struct wlr_scene_tree *parent, struct wlr_buffer *buf) {
	struct wlr_scene_buffer *b = calloc(1, sizeof(*b));
	b->node.enabled = true; b->node.parent = parent; b->node.type = 1; b->buffer = buf; b->opacity = 1;
	wl_list_insert(parent->children.prev, &b->node.link);
	struct rec *r = calloc(1, sizeof(*r)); r->b = b; wl_list_insert(all_buffers.prev, &r->link);
	return b;
}
void wlr_scene_node_lower_to_bottom(struct wlr_scene_node *n) {
	wl_list_remove(&n->link); wl_list_insert(&n->parent->children, &n->link);
}
void wlr_scene_node_raise_to_top(struct wlr_scene_node *n) {
	wl_list_remove(&n->link); wl_list_insert(n->parent->children.prev, &n->link);
}
void wlr_scene_node_reparent(struct wlr_scene_node *n, struct wlr_scene_tree *p) {
	wl_list_remove(&n->link); n->parent = p; wl_list_insert(p->children.prev, &n->link);
}
static int dirty_marks;
void wlr_scene_optimized_blur_mark_dirty(struct wlr_scene_optimized_blur *b) { b->dirty++; dirty_marks++; }
MangoSceneNode *mango_scene_node_set(struct wlr_scene_node *node, uint32_t type, void *owner) {
	MangoSceneNode *d = calloc(1, sizeof(*d)); d->type = type; d->owner = owner; node->data = d; return d;
}
void mango_scene_node_set_ignore_hit(struct wlr_scene_node *node, bool ignore_hit) {
	if (node->data) ((MangoSceneNode *)node->data)->ignore_hit = ignore_hit;
}
void wlr_scene_node_set_enabled(struct wlr_scene_node *n, bool e) { n->enabled = e; n_en++; }
void wlr_scene_node_set_position(struct wlr_scene_node *n, int x, int y) { if (n->type) n_pos++; n->x = x; n->y = y; }
void wlr_scene_node_destroy(struct wlr_scene_node *n) {
	wl_list_remove(&n->link);
	if (n->type) {
		struct rec *r, *t;
		wl_list_for_each_safe(r, t, &all_buffers, link) if (&r->b->node == n) { wl_list_remove(&r->link); free(r); }
	}
	free(n);
}
void wlr_scene_buffer_set_buffer(struct wlr_scene_buffer *b, struct wlr_buffer *buf) { b->buffer = buf; n_buf++; }
void wlr_scene_buffer_set_source_box(struct wlr_scene_buffer *b, const struct wlr_fbox *box) { b->src = *box; n_src++; }
void wlr_scene_buffer_set_dest_size(struct wlr_scene_buffer *b, int w, int h) { b->dw = w; b->dh = h; }
void wlr_scene_buffer_set_opacity(struct wlr_scene_buffer *b, float o) { b->opacity = o; n_op++; }

/* ── timer ── */
static wl_event_loop_timer_func_t timer_cb; static int timer_ms = -1;
struct wl_event_source *wl_event_loop_add_timer(struct wl_event_loop *l, wl_event_loop_timer_func_t f, void *d) {
	(void)l; (void)d; timer_cb = f; return (struct wl_event_source *)1;
}
int wl_event_source_timer_update(struct wl_event_source *s, int ms) { (void)s; timer_ms = ms; return 0; }

const char *client_get_appid(Client *c) { return c->appid; }

/* ── draw what the scene shows ── */
static void render(Monitor *m, struct wlr_scene_tree *tree, const char *path) {
	int W = m->m.width, H = m->m.height;
	cairo_surface_t *out = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, W, H);
	cairo_t *cr = cairo_create(out);
	cairo_pattern_t *g = cairo_pattern_create_linear(0, 0, W, H);
	cairo_pattern_add_color_stop_rgb(g, 0, 0.10, 0.11, 0.17);
	cairo_pattern_add_color_stop_rgb(g, 1, 0.20, 0.13, 0.24);
	cairo_set_source(cr, g); cairo_paint(cr); cairo_pattern_destroy(g);
	if (tree->node.enabled) {
		struct wlr_scene_node *n;
		wl_list_for_each(n, &tree->children, link) {
			struct wlr_scene_buffer *b = (struct wlr_scene_buffer *)n;
			if (!n->enabled || !b->buffer) continue;
			cairo_surface_t *s = ((struct sprite_view *)b->buffer)->surface;
			int x = tree->node.x - m->m.x + n->x, y = tree->node.y - m->m.y + n->y;
			cairo_save(cr);
			cairo_rectangle(cr, x, y, b->dw, b->dh); cairo_clip(cr);
			cairo_translate(cr, x, y);
			cairo_scale(cr, b->dw / b->src.width, b->dh / b->src.height);
			cairo_set_source_surface(cr, s, -b->src.x, -b->src.y);
			cairo_paint_with_alpha(cr, b->opacity);
			cairo_restore(cr);
		}
	}
	cairo_destroy(cr);
	cairo_surface_write_to_png(out, path);
	cairo_surface_destroy(out);
}

static void step(double ms) { fake_ns += (long long)(ms * 1e6); timer_cb(NULL); }

int main(int argc, char **argv) {
	const char *kind = argc > 1 ? argv[1] : "petals";
	const char *outdir = argc > 2 ? argv[2] : "/tmp/ph/out";
	wl_list_init(&all_buffers);
	wl_list_init(&server.monitors); wl_list_init(&server.clients);
	server.event_loop = (struct wl_event_loop *)1;
	for (int i = 0; i < NUM_LAYERS; i++) server.layers[i] = wlr_scene_tree_create(NULL);
	/* something already on the bottom layer: a widget surface */
	wlr_scene_tree_create(server.layers[LyrBottom]);

	config = (Config){prism_particles_kind_from(kind), 100, 13, 45, 60, 100, 100, 100, 24, 1, {0}};
	prism_particles_colors_from("f4a7c0,c9a7f4,ffffffff", config.prism_particles_colors);
	printf("colors %06x %06x %06x\n", config.prism_particles_colors[0], config.prism_particles_colors[1], config.prism_particles_colors[2]);

	/* two monitors side by side: the second one is HiDPI */
	struct wlr_output o1 = {true, 1.0f}, o2 = {true, 2.0f};
	static struct wlr_scene_optimized_blur bl1, bl2;
	Monitor m1 = {.blur = &bl1, .wlr_output = &o1, .scene_output = (void *)1, .m = {0, 0, 1920, 1080}, .tagset = {1, 1}};
	Monitor m2 = {.blur = &bl2, .wlr_output = &o2, .scene_output = (void *)1, .m = {1920, 0, 1280, 800}, .tagset = {1, 1}};
	wl_list_insert(server.monitors.prev, &m1.link);
	wl_list_insert(server.monitors.prev, &m2.link);

	prism_particles_reconfigure();
	if (!timer_cb) { puts("no timer"); return 1; }
	step(0);

	/* find the trees: children of the bottom layer other than the widget */
	struct wlr_scene_tree *trees[2] = {0};
	int nt = 0;
	struct wlr_scene_node *n;
	wl_list_for_each(n, &server.layers[LyrBottom]->children, link) {
		struct wlr_scene_tree *t = (struct wlr_scene_tree *)n;
		if (!wl_list_empty(&t->children) && nt < 2) trees[nt++] = t;
	}
	struct wlr_scene_node *first = wl_container_of(server.layers[LyrBottom]->children.next, first, link);
	printf("trees %d, particle tree is lowest on the bottom layer: %s\n", nt,
		   (first == &trees[0]->node || first == &trees[1]->node) ? "yes" : "NO");
	/* trees are inserted at the front of pmons: map to monitors by position */
	struct wlr_scene_tree *t1 = trees[0]->node.x == 0 ? trees[0] : trees[1];
	struct wlr_scene_tree *t2 = t1 == trees[0] ? trees[1] : trees[0];

	/* run 20 s of particle time, check crop bounds every frame */
	long bad = 0, frames = 0, shown = 0;
	struct timespec c0, c1; clock_gettime(CLOCK_MONOTONIC, &c0);
	n_pos = n_buf = n_src = n_op = n_en = 0;
	char path[256];
	for (int f = 0; f < 24 * 20; f++) {
		step(1000.0 / 24);
		frames++;
		struct wlr_scene_tree *ts[2] = {t1, t2}; Monitor *ms[2] = {&m1, &m2};
		for (int k = 0; k < 2; k++) {
			wl_list_for_each(n, &ts[k]->children, link) {
				struct wlr_scene_buffer *b = (struct wlr_scene_buffer *)n;
				if (!n->enabled) continue;
				shown++;
				if (n->x < 0 || n->y < 0 || n->x + b->dw > ms[k]->m.width || n->y + b->dh > ms[k]->m.height) bad++;
				if (b->src.x < -0.01 || b->src.y < -0.01 || b->src.x + b->src.width > b->buffer->width + 0.01 ||
					b->src.y + b->src.height > b->buffer->height + 0.01) bad++;
			}
		}
		if (!getenv("NOPNG") && (getenv("ALL") ? f < 24 * 4 : (f % 6 == 0 && f < 24 * 4))) {
			snprintf(path, sizeof path, "%s/%s-%03d.png", outdir, kind, getenv("ALL") ? f : f / 6);
			render(&m1, t1, path);
		}
	}
	clock_gettime(CLOCK_MONOTONIC, &c1);
	double cpu_ms = (c1.tv_sec - c0.tv_sec) * 1e3 + (c1.tv_nsec - c0.tv_nsec) / 1e6;
	printf("%ld frames, %.1f particles shown per frame, out of bounds %ld\n", frames, (double)shown / frames, bad);
	printf("per frame: %.1f moves, %.1f buffer swaps, %.1f crops, %.1f opacity, cpu %.3f ms (incl. sprite drawing)\n",
		   (double)n_pos / frames, (double)n_buf / frames, (double)n_src / frames, (double)n_op / frames, cpu_ms / frames);
	snprintf(path, sizeof path, "%s/%s-hidpi.png", outdir, kind);
	render(&m2, t2, path);
	printf("next tick in %d ms\n", timer_ms);

	/* a window opens on monitor 1: its particles go, the timer keeps going for monitor 2 */
	Client c = {.mon = &m1, .tags = 1, .appid = "kitty"};
	wl_list_insert(&server.clients, &c.link);
	step(42);
	printf("window on m1: tree1 %s, tree2 %s, next tick %d ms\n", t1->node.enabled ? "shown" : "hidden", t2->node.enabled ? "shown" : "hidden", timer_ms);
	Client c2 = {.mon = &m2, .tags = 1, .appid = "prismshell-settings"};
	wl_list_insert(&server.clients, &c2.link);
	step(42);
	printf("settings on m2 (doesn't count): tree2 %s\n", t2->node.enabled ? "shown" : "hidden");
	c2.appid = "firefox";
	step(42);
	printf("windows everywhere: next tick %d ms (poll)\n", timer_ms);
	/* placement: the pointer passes through the particles */
	printf("ignore_hit on the tree: %s\n", t1->node.data && ((MangoSceneNode *)t1->node.data)->ignore_hit ? "yes" : "NO");
	/* blurred translucent windows over the particles: they move into the background layer and the cache is redrawn */
	config.blur = 1; config.blur_optimized = 1; config.prism_particles_pause_windows = 0;
	c2.appid = "kitty"; c.no_blur = false;
	int d0 = dirty_marks;
	step(42); step(42);
	printf("blur under windows: tree1 in %s, blur cache marks per frame %.1f\n",
		   t1->node.parent == server.layers[LyrBg] ? "LyrBg (blurred)" : t1->node.parent == server.layers[LyrBottom] ? "LyrBottom" : "other",
		   (dirty_marks - d0) / 2.0);
	c.no_blur = true; c2.no_blur = true;
	d0 = dirty_marks; step(42); int d1 = dirty_marks; step(42);
	printf("no blurred windows: tree1 in %s, marks when leaving %d, then %d per frame\n",
		   t1->node.parent == server.layers[LyrBottom] ? "LyrBottom" : "other", d1 - d0, dirty_marks - d1);
	/* over the windows: under the panel, the page's windows don't hide them, full screen does */
	config.prism_particles_over_windows = 1; config.prism_particles_pause_windows = 1;
	step(42);
	printf("over windows: tree1 in %s, %s\n", t1->node.parent == server.layers[LyrTop] ? "LyrTop (lowest)" : "other",
		   t1->node.enabled ? "shown with windows" : "HIDDEN");
	c.isfullscreen = true; step(42);
	printf("full screen: tree1 %s\n", t1->node.enabled ? "SHOWN" : "hidden");
	c.isfullscreen = false; config.prism_particles_over_windows = 0;
	/* off: everything freed, timer sleeps */
	wl_list_remove(&c.link); wl_list_remove(&c2.link);
	config.prism_particles = 0;
	prism_particles_reconfigure();
	step(1);
	int left = 0;
	wl_list_for_each(n, &server.layers[LyrBottom]->children, link) left++;
	printf("off: nodes left on the bottom layer %d (the widget only = 1), next tick %d\n", left, timer_ms);
	return 0;
}
