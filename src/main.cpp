/*
 * Open Euro Truck Multiplayer — Client entry point
 * Open Euro Truck Multiplayer 客户端入口。
 *
 * Copyright (C) Open Euro Truck Multiplayer contributors
 * This program is free software under GPL-3.0-or-later.
 */

#include "main_window.hpp"

#include <QApplication>
#include <QCommandLineOption>
#include <QCommandLineParser>
#include <QDir>
#include <QFile>
#include <QTextStream>

int main(int argc, char *argv[])
{
  QApplication application(argc, argv);
  QCoreApplication::setApplicationName("Open Euro Truck Multiplayer");
  QCoreApplication::setOrganizationName("OpenEuroTruckMultiplayer");

  QCommandLineParser parser;
  parser.setApplicationDescription(
      "Open Euro Truck Multiplayer Client — portable Qt 6 desktop client");
  parser.addHelpOption();
  const QCommandLineOption smokeTestOption(
      "smoke-test", "Construct the main window without showing it (CI smoke test).");
  parser.addOption(smokeTestOption);
  parser.process(application);

  // Keep portable user data beside the executable, not in the OS profile.
  // 便携化：配置、日志和运行数据均保存在可执行文件所在目录。
  const QString applicationDirectory = QCoreApplication::applicationDirPath();
  QDir().mkpath(applicationDirectory + "/config");
  QDir().mkpath(applicationDirectory + "/data");

  MainWindow window;
  if (parser.isSet(smokeTestOption))
    return 0;

  window.show();
  return application.exec();
}
