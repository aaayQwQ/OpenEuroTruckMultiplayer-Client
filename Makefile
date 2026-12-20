# GNU Make build for Open Euro Truck Multiplayer Client.
# GNU Make 构建文件；不使用 CMake。

CXX ?= c++
EXEEXT :=
ifeq ($(OS),Windows_NT)
  EXEEXT := .exe
endif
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

PROGRAM := oetm-client$(EXEEXT)
BUILD_DIR := build
TARGET := $(BUILD_DIR)/$(PROGRAM)
SOURCES := src/main.cpp src/main_window.cpp
OBJECTS := $(SOURCES:src/%.cpp=$(BUILD_DIR)/%.o)
DEPENDS := $(OBJECTS:.o=.d)

PACKAGE_DIR := dist/OpenEuroTruckMultiplayer-Client
PREFIX ?= /usr/local
DESTDIR ?=

.PHONY: all clean distclean check install uninstall run package

all: $(TARGET)

$(TARGET): $(OBJECTS)
	$(CXX) $(LDFLAGS) -o $@ $(OBJECTS) $(LDLIBS)

$(BUILD_DIR)/%.o: src/%.cpp
	mkdir -p $(BUILD_DIR)
	$(CXX) $(CPPFLAGS) $(CXXFLAGS) -MMD -MP -c $< -o $@

check: $(TARGET)
	QT_QPA_PLATFORM=offscreen $(TARGET) --help

run: $(TARGET)
	./$(TARGET)

# Stage a portable application directory. Qt runtime deployment is handled
# by the matching platform tool when it is available (windeployqt/macdeployqt).
# 整理便携目录；若平台部署工具存在，则一并复制 Qt 运行库。
package: $(TARGET)
	rm -rf "$(PACKAGE_DIR)"
	mkdir -p "$(PACKAGE_DIR)/config" "$(PACKAGE_DIR)/data"
	cp $(TARGET) "$(PACKAGE_DIR)/"
	cp config/client.ini.example "$(PACKAGE_DIR)/config/client.ini"
	cp config/media.ini.example "$(PACKAGE_DIR)/config/media.ini"
	printf '[Paths]\nPlugins=plugins\n' > "$(PACKAGE_DIR)/qt.conf"
	if command -v windeployqt >/dev/null 2>&1; then windeployqt --no-translations "$(PACKAGE_DIR)/$(PROGRAM)"; fi
	if command -v macdeployqt >/dev/null 2>&1; then macdeployqt "$(PACKAGE_DIR)/$(PROGRAM).app"; fi

install: $(TARGET)
	install -d "$(DESTDIR)$(PREFIX)/bin"
	install -m 755 $(TARGET) "$(DESTDIR)$(PREFIX)/bin/$(PROGRAM)"

uninstall:
	rm -f "$(DESTDIR)$(PREFIX)/bin/$(PROGRAM)"

clean:
	rm -rf $(BUILD_DIR)

distclean: clean

-include $(DEPENDS)
