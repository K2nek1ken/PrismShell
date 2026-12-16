// prismshell: стенд сравнения размытия scenefx до/после патча (EGL surfaceless, llvmpipe подходит)
// build: gcc -O2 blurtest.c -o bt -lEGL -lGLESv2; SHADERDIR = render/fx_renderer/shaders патченной scenefx
// prismshell: compares scenefx's blur (old: up to full size + effects pass)
// with the patched one (effects folded in, stop at half size) on llvmpipe.
// usage: bt SHADERDIR in.rgba W H passes radius noise out_old.rgba out_new.rgba
#define EGL_EGLEXT_PROTOTYPES
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static int W, H;
static char *slurp(const char *dir, const char *name) {
	char p[512]; snprintf(p, sizeof p, "%s/%s", dir, name);
	FILE *f = fopen(p, "rb"); if (!f) { perror(p); exit(1); }
	fseek(f, 0, SEEK_END); long n = ftell(f); rewind(f);
	char *s = calloc(n + 1, 1); fread(s, 1, n, f); fclose(f); return s;
}
static GLuint sh(GLenum t, const char *src) {
	GLuint s = glCreateShader(t); glShaderSource(s, 1, &src, NULL); glCompileShader(s);
	GLint ok; glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
	if (!ok) { char l[2048]; glGetShaderInfoLog(s, sizeof l, NULL, l); fprintf(stderr, "compile: %s\n", l); exit(1); }
	return s;
}
static const char *VERT;
static GLuint prog(const char *frag) {
	GLuint p = glCreateProgram();
	glAttachShader(p, sh(GL_VERTEX_SHADER, VERT)); glAttachShader(p, sh(GL_FRAGMENT_SHADER, frag));
	glBindAttribLocation(p, 0, "pos"); glLinkProgram(p);
	GLint ok; glGetProgramiv(p, GL_LINK_STATUS, &ok); if (!ok) { fprintf(stderr, "link\n"); exit(1); }
	return p;
}
static GLuint tex[3], fbo[3];
static void mk(int i, const void *px) {
	glGenTextures(1, &tex[i]); glBindTexture(GL_TEXTURE_2D, tex[i]);
	glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, W, H, 0, GL_RGBA, GL_UNSIGNED_BYTE, px);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
	glGenFramebuffers(1, &fbo[i]); glBindFramebuffer(GL_FRAMEBUFFER, fbo[i]);
	glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex[i], 0);
}
static const float PROJ[9] = {2, 0, -1, 0, 2, -1, 0, 0, 1}, ID[9] = {1, 0, 0, 0, 1, 0, 0, 0, 1};
static float radius, noise = 0, bri = 0.9f, con = 0.9f, sat = 1.1f;
static void fxenv(void) { if (getenv("FXOFF")) { bri = con = sat = 1; } }
// one pass: read tex[src], write fbo[dst] inside the first (w,h) pixels
static void pass(GLuint p, int src, int dst, int w, int h, float hx, float hy, int fx, float uvscale) {
	glBindFramebuffer(GL_FRAMEBUFFER, fbo[dst]); glViewport(0, 0, W, H);
	glEnable(GL_SCISSOR_TEST); glScissor(0, 0, w, h);
	glUseProgram(p);
	glActiveTexture(GL_TEXTURE0); glBindTexture(GL_TEXTURE_2D, tex[src]);
	glUniform1i(glGetUniformLocation(p, "tex"), 0);
	glUniformMatrix3fv(glGetUniformLocation(p, "proj"), 1, GL_FALSE, PROJ);
	float tp[9]; memcpy(tp, ID, sizeof tp); tp[0] = tp[4] = uvscale;
	glUniformMatrix3fv(glGetUniformLocation(p, "tex_proj"), 1, GL_FALSE, tp);
	glUniform1f(glGetUniformLocation(p, "radius"), radius);
	glUniform2f(glGetUniformLocation(p, "halfpixel"), hx, hy);
	if (fx) {
		glUniform1f(glGetUniformLocation(p, "noise"), noise);
		glUniform1f(glGetUniformLocation(p, "brightness"), bri);
		glUniform1f(glGetUniformLocation(p, "contrast"), con);
		glUniform1f(glGetUniformLocation(p, "saturation"), sat);
	}
	static const float q[] = {0, 0, 1, 0, 0, 1, 1, 1};
	glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, q); glEnableVertexAttribArray(0);
	glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
}
static int cd(int v, int k) { return (v + (1 << k) - 1) >> k; }

int main(int argc, char **argv) {
	if (argc < 10) return 2;
	const char *dir = argv[1]; W = atoi(argv[3]); H = atoi(argv[4]);
	fxenv(); int passes = atoi(argv[5]); radius = atof(argv[6]); noise = atof(argv[7]);
	EGLDisplay d = eglGetPlatformDisplay(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL);
	eglInitialize(d, NULL, NULL); eglBindAPI(EGL_OPENGL_ES_API);
	const EGLint ca[] = {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE};
	EGLContext c = eglCreateContext(d, EGL_NO_CONFIG_KHR, EGL_NO_CONTEXT, ca);
	if (!eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, c)) { fprintf(stderr, "egl\n"); return 1; }
	VERT = slurp(dir, "common.vert");
	GLuint b1 = prog(slurp(dir, "blur1.frag")), b2 = prog(slurp(dir, "blur2.frag"));
	GLuint fxp = prog(slurp(dir, "blur_effects.frag")), b2fx = prog(slurp(dir, "blur2_effects.frag"));
	GLuint cp = prog("precision mediump float; varying vec2 v_texcoord; uniform sampler2D tex;"
		"void main(){ gl_FragColor = texture2D(tex, v_texcoord); }");
	FILE *f = fopen(argv[2], "rb"); unsigned char *px = malloc(W * H * 4); fread(px, 1, W * H * 4, f); fclose(f);
	mk(0, px); mk(1, NULL); mk(2, NULL);
	float dh[2] = {0.5f / (W / 2.0f), 0.5f / (H / 2.0f)}, uh[2] = {0.5f / (W * 2.0f), 0.5f / (H * 2.0f)};
	for (int variant = 0; variant < 2; variant++) {
		struct timespec t0, t1; glFinish(); clock_gettime(CLOCK_MONOTONIC, &t0);
		int reps = 5;
		for (int r = 0; r < reps; r++) {
			int cur = 0, nxt = 1;
#define SWAP() do { cur = nxt; nxt = nxt == 1 ? 2 : 1; } while (0)
			for (int i = 0; i < passes; i++) { pass(b1, cur, nxt, cd(W, i + 1), cd(H, i + 1), dh[0], dh[1], 0, 1); SWAP(); }
			int last = variant == 1 && passes >= 2 ? 1 : 0;
			for (int i = passes - 1; i >= last; i--) {
				int fx = variant == 1 && i == last && !getenv("NOFUSE");
				pass(fx ? b2fx : b2, cur, nxt, cd(W, i), cd(H, i), uh[0], uh[1], fx, 1); SWAP();
			}
			if (variant == 0) { pass(fxp, cur, nxt, W, H, 0, 0, 1, 1); SWAP(); }
			// composite into fbo 0's slot? use the free one: copy/stretch into nxt
			pass(cp, cur, nxt, W, H, 0, 0, 0, last ? 0.5f : 1.0f);
			if (r == reps - 1) {
				glBindFramebuffer(GL_FRAMEBUFFER, fbo[nxt]);
				unsigned char *out = malloc(W * H * 4);
				glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, out);
				FILE *o = fopen(argv[8 + variant], "wb"); fwrite(out, 1, W * H * 4, o); fclose(o);
			}
		}
		glFinish(); clock_gettime(CLOCK_MONOTONIC, &t1);
		printf("%s %.1f ms\n", variant ? "new" : "old",
			((t1.tv_sec - t0.tv_sec) * 1e3 + (t1.tv_nsec - t0.tv_nsec) / 1e6) / reps);
	}
	return 0;
}
