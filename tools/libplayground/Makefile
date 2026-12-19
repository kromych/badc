CC ?= cc
AR ?= ar
CFLAGS ?= -std=c11 -O2 -Wall -Wextra -Werror
INC := -Iinclude

UNAME_S := $(shell uname -s)
SDL_CFLAGS := $(shell pkg-config --cflags sdl2 2>/dev/null)
SDL_LIBS := $(shell pkg-config --libs sdl2 2>/dev/null)

ifeq ($(UNAME_S),Darwin)
  GL_LIBS := -framework OpenGL
  SHLIB := libplayground.dylib
  SHFLAGS := -dynamiclib -install_name @rpath/libplayground.dylib
else
  GL_LIBS := -lGL -lm
  SHLIB := libplayground.so
  SHFLAGS := -shared
endif

.PHONY: all headless shared test clean

all: libplayground.a $(SHLIB)

libplayground.o: libplayground.c include/playground.h
	$(CC) $(CFLAGS) -fPIC $(INC) $(SDL_CFLAGS) -c libplayground.c -o $@

libplayground.a: libplayground.o
	$(AR) rcs $@ $<

$(SHLIB): libplayground.o
	$(CC) $(SHFLAGS) $< $(SDL_LIBS) $(GL_LIBS) -lm -o $@

libplayground_headless.o: libplayground.c include/playground.h
	$(CC) $(CFLAGS) -fPIC -DPG_HEADLESS_ONLY=1 $(INC) -c libplayground.c -o $@

libplayground_headless.a: libplayground_headless.o
	$(AR) rcs $@ $<

smoke: smoke.c libplayground.a
	$(CC) $(CFLAGS) $(INC) smoke.c libplayground.a $(SDL_LIBS) $(GL_LIBS) -lm -o $@

smoke_headless: smoke.c libplayground_headless.a
	$(CC) $(CFLAGS) $(INC) smoke.c libplayground_headless.a -lm -o $@

test: all smoke smoke_headless
	PG_HEADLESS=1 PG_MAX_FRAMES=4 ./smoke
	PG_MAX_FRAMES=4 ./smoke_headless

clean:
	rm -f libplayground.o libplayground.a libplayground.dylib libplayground.so libplayground_headless.o libplayground_headless.a smoke smoke_headless
