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

ifeq ($(OS),Windows_NT)
  # Keep the MinGW C/C++ runtime out of the portable folder as DLL dependencies.
  # Windows 便携包静态链接 MinGW C/C++ 运行库。
  LDFLAGS += -static-libgcc -static-libstdc++
endif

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
	QT_QPA_PLATFORM=offscreen $(TARGET) --smoke-test

run: $(TARGET)
	./$(TARGET)

# Stage a portable application folder and deploy Qt runtime libraries.
# 整理便携目录，并调用对应平台的 Qt 部署工具复制运行库。
package: $(TARGET)
	rm -rf "$(PACKAGE_DIR)"
	mkdir -p "$(PACKAGE_DIR)/config" "$(PACKAGE_DIR)/data"
	cp $(TARGET) "$(PACKAGE_DIR)/"
	cp config/client.ini.example "$(PACKAGE_DIR)/config/client.ini"
	cp config/media.ini.example "$(PACKAGE_DIR)/config/media.ini"
	case "$$(uname -s)" in \
	  MINGW*|MSYS*) \
	    printf '[Paths]\nPlugins=plugins\n' > "$(PACKAGE_DIR)/qt.conf"; \
	    if command -v windeployqt >/dev/null 2>&1; then \
	      windeployqt --no-translations --compiler-runtime "$(PACKAGE_DIR)/$(PROGRAM)"; \
	    else echo "windeployqt was not found in PATH"; exit 1; fi ;; \
	  Darwin) \
	    app="$(PACKAGE_DIR)/OpenEuroTruckMultiplayer.app"; \
	    mkdir -p "$$app/Contents/MacOS" "$$app/Contents/Resources"; \
	    mv "$(PACKAGE_DIR)/$(PROGRAM)" "$$app/Contents/MacOS/$(PROGRAM)"; \
	    mv "$(PACKAGE_DIR)/config" "$$app/Contents/MacOS/config"; \
	    mv "$(PACKAGE_DIR)/data" "$$app/Contents/MacOS/data"; \
	    printf '%s\n' '<?xml version="1.0" encoding="UTF-8"?>' '<plist version="1.0"><dict><key>CFBundleExecutable</key><string>$(PROGRAM)</string><key>CFBundleIdentifier</key><string>org.opentruckmultiplayer.client</string><key>CFBundleName</key><string>Open Euro Truck Multiplayer</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>' > "$$app/Contents/Info.plist"; \
	    if command -v macdeployqt >/dev/null 2>&1; then macdeployqt "$$app" -always-overwrite; \
	    else echo "macdeployqt was not found in PATH"; exit 1; fi ;; \
	  Linux*) \
	    if command -v linuxdeployqt >/dev/null 2>&1; then \
	      linuxdeployqt "$(PACKAGE_DIR)/$(PROGRAM)" -bundle-non-qt-libs -no-translations; \
	    else echo "Staged successfully; install Qt 6 Widgets/Network on the target system or add linuxdeployqt for bundled deployment."; fi ;; \
	  *) echo "Unsupported packaging platform: $$(uname -s)"; exit 1 ;; \
	esac

install: $(TARGET)
	install -d "$(DESTDIR)$(PREFIX)/bin"
	install -m 755 $(TARGET) "$(DESTDIR)$(PREFIX)/bin/$(PROGRAM)"

uninstall:
	rm -f "$(DESTDIR)$(PREFIX)/bin/$(PROGRAM)"

clean:
	rm -rf $(BUILD_DIR)

distclean: clean

-include $(DEPENDS)
