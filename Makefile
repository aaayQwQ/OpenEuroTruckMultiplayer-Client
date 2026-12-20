# GNU Make build for Open Euro Truck Multiplayer Client.
# GNU Make 构建文件；不使用 CMake。

CXX ?= c++
PKG_CONFIG ?= pkg-config
QT_PACKAGES := Qt6Widgets Qt6Network
QT_CFLAGS := $(shell $(PKG_CONFIG) --cflags $(QT_PACKAGES) 2>/dev/null)
QT_LIBS := $(shell $(PKG_CONFIG) --libs $(QT_PACKAGES) 2>/dev/null)

ifeq ($(strip $(QT_LIBS)),)
  $(error Qt 6 development files not found. Install Qt6 Widgets/Network and pkg-config.)
endif

CPPFLAGS ?= -Isrc
CPPFLAGS += $(QT_CFLAGS)
CXXFLAGS ?= -O2 -std=c++17 -Wall -Wextra -Wpedantic
CXXFLAGS += -std=c++17
LDFLAGS ?=
LDLIBS ?=
LDLIBS += $(QT_LIBS)

PROGRAM := oetm-client
BUILD_DIR := build
TARGET := $(BUILD_DIR)/$(PROGRAM)
SOURCES := src/main.cpp src/main_window.cpp
OBJECTS := $(SOURCES:src/%.cpp=$(BUILD_DIR)/%.o)
DEPENDS := $(OBJECTS:.o=.d)

PREFIX ?= /usr/local
DESTDIR ?=

.PHONY: all clean distclean check install uninstall run

all: $(TARGET)

$(TARGET): $(OBJECTS)
	$(CXX) $(LDFLAGS) -o $@ $(OBJECTS) $(LDLIBS)

$(BUILD_DIR)/%.o: src/%.cpp
	mkdir -p $(BUILD_DIR)
	$(CXX) $(CPPFLAGS) $(CXXFLAGS) -MMD -MP -c $< -o $@

check: $(TARGET)
	$(TARGET) --help

run: $(TARGET)
	./$(TARGET)

install: $(TARGET)
	install -d "$(DESTDIR)$(PREFIX)/bin"
	install -m 755 $(TARGET) "$(DESTDIR)$(PREFIX)/bin/$(PROGRAM)"

uninstall:
	rm -f "$(DESTDIR)$(PREFIX)/bin/$(PROGRAM)"

clean:
	rm -rf $(BUILD_DIR)

distclean: clean

-include $(DEPENDS)
