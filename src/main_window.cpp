/*
 * Open Euro Truck Multiplayer — Qt 6 Client
 * Copyright (C) Open Euro Truck Multiplayer contributors
 *
 * Main desktop interface, portable settings, TCP chat, and basic HUD preview.
 * 主桌面界面、便携化配置、TCP 聊天和基础 HUD 预览。
 */

#include "main_window.hpp"

#include <algorithm>
#include <memory>

#include <QApplication>
#include <QBuffer>
#include <QImageReader>
#include <QAbstractSocket>
#include <QElapsedTimer>
#include <QAbstractItemView>
#include <QColor>
#include <QCoreApplication>
#include <QEvent>
#include <QFont>
#include <QSizePolicy>
#include <QStringList>
#include <QDateTime>
#include <QDesktopServices>
#include <QDialog>
#include <QDialogButtonBox>
#include <QDir>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QFormLayout>
#include <QFrame>
#include <QHeaderView>
#include <QHBoxLayout>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMessageBox>
#include <QMouseEvent>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QPainter>
#include <QProcess>
#include <QPushButton>
#include <QSettings>
#include <QSpinBox>
#include <QStackedWidget>
#include <QTableWidget>
#include <QTextEdit>
#include <QTcpSocket>
#include <QTimer>
#include <QUrl>
#include <QVBoxLayout>

namespace
{
QString cleanProtocolField(QString value)
{
  value.replace('\t', ' ');
  value.replace('\r', ' ');
  value.replace('\n', ' ');
  return value.trimmed();
}

QString limitUtf8Bytes(const QString &value, qsizetype maximumBytes)
{
  QByteArray encoded = value.toUtf8();
  if (encoded.size() <= maximumBytes)
    return value;

  // Never cut a multi-byte UTF-8 character in the middle.
  // 截断 UTF-8 字节长度时，不能把一个多字节字符切成乱码。
  qsizetype length = maximumBytes;
  while (length > 0 && (static_cast<unsigned char>(encoded.at(length)) & 0xC0U) == 0x80U)
    --length;
  return QString::fromUtf8(encoded.constData(), static_cast<int>(length));
}

QLabel *makeMutedLabel(const QString &text)
{
  auto *label = new QLabel(text);
  label->setObjectName("mutedLabel");
  return label;
}

QPushButton *makeActionButton(const QString &text, const QString &objectName = {})
{
  auto *button = new QPushButton(text);
  button->setObjectName(objectName.isEmpty() ? "actionButton" : objectName);
  button->setCursor(Qt::PointingHandCursor);
  return button;
}

class ServerDialog final : public QDialog
{
public:
  explicit ServerDialog(const ServerProfile &profile, QWidget *parent = nullptr)
    : QDialog(parent)
  {
    setWindowTitle(profile.name.isEmpty() ? tr("Add server") : tr("Edit server"));
    setModal(true);
    resize(390, 210);

    auto *layout = new QVBoxLayout(this);
    auto *form = new QFormLayout();

    nameEdit_ = new QLineEdit(profile.name);
    nameEdit_->setPlaceholderText(tr("Community server"));
    hostEdit_ = new QLineEdit(profile.host);
    hostEdit_->setPlaceholderText("127.0.0.1");
    portSpin_ = new QSpinBox();
    portSpin_->setRange(1, 65535);
    portSpin_->setValue(profile.port);

    form->addRow(tr("Server name"), nameEdit_);
    form->addRow(tr("IP address / Host"), hostEdit_);
    form->addRow(tr("TCP port"), portSpin_);
    layout->addLayout(form);

    auto *buttons = new QDialogButtonBox(
        QDialogButtonBox::Save | QDialogButtonBox::Cancel);
    connect(buttons, &QDialogButtonBox::accepted, this, &QDialog::accept);
    connect(buttons, &QDialogButtonBox::rejected, this, &QDialog::reject);
    layout->addWidget(buttons);
  }

  ServerProfile profile() const
  {
    ServerProfile result;
    result.name = cleanProtocolField(nameEdit_->text());
    result.host = hostEdit_->text().trimmed();
    result.port = static_cast<quint16>(portSpin_->value());
    if (result.name.isEmpty())
      result.name = result.host;
    return result;
  }

private:
  QLineEdit *nameEdit_ = nullptr;
  QLineEdit *hostEdit_ = nullptr;
  QSpinBox *portSpin_ = nullptr;
};
} // namespace

BannerWidget::BannerWidget(QWidget *parent)
  : QWidget(parent)
{
  setMinimumHeight(220);
  setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
  setObjectName("heroBanner");
}

void BannerWidget::setArtwork(const QPixmap &artwork)
{
  artwork_ = artwork;
  update();
}

void BannerWidget::paintEvent(QPaintEvent *event)
{
  Q_UNUSED(event);
  QPainter painter(this);
  painter.setRenderHint(QPainter::SmoothPixmapTransform, true);

  QLinearGradient background(0, 0, width(), height());
  background.setColorAt(0.0, QColor("#25465b"));
  background.setColorAt(0.55, QColor("#172c3d"));
  background.setColorAt(1.0, QColor("#101820"));
  painter.fillRect(rect(), background);

  if (!artwork_.isNull())
    {
      const QPixmap scaled = artwork_.scaled(size(), Qt::KeepAspectRatioByExpanding,
                                              Qt::SmoothTransformation);
      const QPoint origin((width() - scaled.width()) / 2,
                          (height() - scaled.height()) / 2);
      painter.drawPixmap(origin, scaled);
      QLinearGradient shade(0, 0, 0, height());
      shade.setColorAt(0.0, QColor(7, 14, 22, 80));
      shade.setColorAt(1.0, QColor(7, 14, 22, 205));
      painter.fillRect(rect(), shade);
    }

  painter.setPen(Qt::white);
  QFont headline = painter.font();
  headline.setPixelSize(30);
  headline.setWeight(QFont::DemiBold);
  painter.setFont(headline);
  painter.drawText(QRect(30, 42, width() - 60, 48),
                   Qt::AlignLeft | Qt::AlignVCenter,
                   tr("OPEN ROAD. REAL DRIVERS."));
  QFont subtitle = painter.font();
  subtitle.setPixelSize(14);
  subtitle.setWeight(QFont::Normal);
  painter.setFont(subtitle);
  painter.setPen(QColor("#d9e5ed"));
  painter.drawText(QRect(32, 92, width() - 64, 32),
                   Qt::AlignLeft | Qt::AlignVCenter,
                   tr("A community-built multiplayer foundation for Euro Truck Simulator 2"));
}

MainWindow::MainWindow(QWidget *parent)
  : QMainWindow(parent)
{
  setWindowTitle("Open Euro Truck Multiplayer");
  setMinimumSize(900, 620);
  resize(1120, 740);

  loadSettings();
  buildInterface();

  // Leaving the session page must release the TAB overlay and close chat UI.
  // 离开联机会话页时，必须释放 TAB 玩家面板并关闭聊天界面。
  connect(pages_, &QStackedWidget::currentChanged, this, [this](int pageIndex) {
    if (pageIndex != 3)
      {
        tabHeld_ = false;
        setNearbyPanelVisible(false);
        chatPanel_->hide();
      }
  });

  socket_ = new QTcpSocket(this);
  pingClock_.start();
  connect(socket_, &QTcpSocket::connected, this, [this]() {
    setConnectionStatus(tr("Connected · sending handshake"));
    const QString safeNickname = limitUtf8Bytes(cleanProtocolField(nickname_), 32);
    sendProtocolLine("HELLO\t1\t" + safeNickname);
    pages_->setCurrentIndex(3);
    appendChatLine(tr("Connecting to %1:%2 …").arg(activeHost_).arg(activePort_));
  });

  connect(socket_, &QTcpSocket::readyRead, this, [this]() {
    receiveBuffer_.append(socket_->readAll());

    // Enforce the same 4096-byte line limit as the server before parsing.
    // 在解析前执行与服务端一致的 4096 字节单行限制。
    for (;;)
      {
        const qsizetype newline = receiveBuffer_.indexOf('\n');
        if (newline < 0)
          {
            if (receiveBuffer_.size() > 4096)
              {
                writeLog("Protocol line exceeded 4096 bytes; closing connection.");
                socket_->abort();
              }
            break;
          }

        if (newline > 4096)
          {
            writeLog("Protocol line exceeded 4096 bytes; closing connection.");
            socket_->abort();
            return;
          }

        QByteArray packet = receiveBuffer_.left(newline);
        receiveBuffer_.remove(0, newline + 1);
        if (packet.endsWith('\r'))
          packet.chop(1);
        handleServerLine(QString::fromUtf8(packet));
      }
  });

  connect(socket_, &QTcpSocket::disconnected, this, [this]() {
    const bool timedOut = connectionTimedOut_;
    connectionTimedOut_ = false;
    setConnectionStatus(timedOut ? tr("Connection timed out") : tr("Disconnected"));
    pingStatus_->setText(tr("Ping: --"));
    playerId_ = 0;
    tabHeld_ = false;
    players_.clear();
    nearbyList_->clear();
    setNearbyPanelVisible(false);
    chatPanel_->hide();
    appendChatLine(timedOut
        ? tr("Connection timed out. Check the address and port.")
        : tr("The server connection was closed."));
    writeLog(timedOut ? "Connection attempt timed out." : "Server disconnected.");
  });

  connect(socket_, &QTcpSocket::errorOccurred, this,
          [this](QAbstractSocket::SocketError) {
    setConnectionStatus(socket_->errorString());
    writeLog("Socket error: " + socket_->errorString());
  });

  pingTimer_ = new QTimer(this);
  pingTimer_->setInterval(5000);
  connect(pingTimer_, &QTimer::timeout, this, [this]() {
    if (socket_->state() == QAbstractSocket::ConnectedState)
      {
        const qint64 sentAt = pingClock_.elapsed();
        sendProtocolLine("PING\t" + QString::number(sentAt));
      }
  });
  pingTimer_->start();

  network_ = new QNetworkAccessManager(this);
  QSettings media(applicationDirectory() + "/config/media.ini", QSettings::IniFormat);
  if (!QFileInfo::exists(applicationDirectory() + "/config/media.ini"))
    {
      media.setValue("artwork/image_url",
          "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/227300/header.jpg");
      media.setValue("artwork/source_url", "https://eurotrucksimulator2.com/");
      media.sync();
    }
  loadRemoteArtwork(media.value("artwork/image_url").toString());

  qApp->installEventFilter(this);

  setStyleSheet(
      "QMainWindow { background:#111820; color:#e8eef3; }"
      "QWidget { color:#e8eef3; font-family:'Segoe UI',sans-serif; font-size:13px; }"
      "QFrame#sidebar { background:#0b1117; border-right:1px solid #263441; }"
      "QLabel#brand { color:#f2f6f8; font-size:19px; font-weight:700; }"
      "QLabel#brandSub { color:#8293a0; font-size:10px; }"
      "QPushButton#navButton { text-align:left; padding:12px 14px; border:0;"
      " border-radius:7px; color:#a9b7c2; background:transparent; }"
      "QPushButton#navButton:hover { background:#1a2935; color:white; }"
      "QPushButton#actionButton { background:#d96b35; color:white; border:0;"
      " border-radius:7px; padding:10px 16px; font-weight:600; }"
      "QPushButton#actionButton:hover { background:#ec7c44; }"
      "QPushButton#secondaryButton { background:#202d38; color:#e8eef3; border:1px solid #334654;"
      " border-radius:7px; padding:9px 14px; }"
      "QPushButton#secondaryButton:hover { background:#2a3b49; }"
      "QLabel#mutedLabel { color:#91a2af; }"
      "QLabel#pageTitle { font-size:24px; font-weight:650; color:#f1f5f7; }"
      "QFrame#panel { background:#18232d; border:1px solid #293a47; border-radius:10px; }"
      "QLineEdit, QSpinBox { background:#101820; border:1px solid #344653;"
      " border-radius:6px; padding:9px; selection-background-color:#d96b35; }"
      "QTableWidget, QListWidget, QTextEdit { background:#111a22; border:1px solid #2a3a46;"
      " border-radius:7px; gridline-color:#263641; }"
      "QHeaderView::section { background:#1a2732; color:#aebdc7; border:0;"
      " padding:8px; font-weight:600; }"
      "QTableWidget::item { padding:7px; }"
      "QTableWidget::item:selected, QListWidget::item:selected { background:#65402e; }"
      "QListWidget::item { padding:7px; }"
      "QTextEdit { padding:8px; }"
      "QScrollBar:vertical { background:#111a22; width:9px; margin:0; }"
      "QScrollBar::handle:vertical { background:#40525f; border-radius:4px; min-height:22px; }"
      "QDialog { background:#17222c; }");
}

QString MainWindow::applicationDirectory() const
{
  return QCoreApplication::applicationDirPath();
}

QString MainWindow::configFilePath() const
{
  return applicationDirectory() + "/config/client.ini";
}

QString MainWindow::dataFilePath() const
{
  return applicationDirectory() + "/data/client.log";
}

void MainWindow::loadSettings()
{
  QDir().mkpath(applicationDirectory() + "/config");
  QDir().mkpath(applicationDirectory() + "/data");

  const bool firstRun = !QFileInfo::exists(configFilePath());
  QSettings settings(configFilePath(), QSettings::IniFormat);
  settings.setFallbacksEnabled(false);
  if (firstRun)
    {
      // Create a real INI file on first launch, not only in memory.
      // 首次启动时创建实际 INI 文件，而不只是使用内存默认值。
      settings.setValue("profile/nickname", "Driver");
      settings.setValue("game/directory", "");
      settings.beginWriteArray("servers", 0);
      settings.endArray();
      settings.sync();
    }
  nickname_ = limitUtf8Bytes(
      cleanProtocolField(settings.value("profile/nickname", "Driver").toString()), 32);
  if (nickname_.isEmpty())
    nickname_ = "Driver";
  gameDirectory_ = settings.value("game/directory", "").toString();

  const int count = std::min(settings.beginReadArray("servers"), 512);
  for (int index = 0; index < count; ++index)
    {
      settings.setArrayIndex(index);
      ServerProfile profile;
      profile.name = settings.value("name").toString();
      profile.host = settings.value("host").toString();
      bool validPort = false;
      const uint configuredPort = settings.value("port", 27015).toUInt(&validPort);
      profile.port = (validPort && configuredPort >= 1 && configuredPort <= 65535)
          ? static_cast<quint16>(configuredPort) : 0;
      if (!profile.host.isEmpty() && profile.port != 0)
        servers_.push_back(profile);
    }
  settings.endArray();
}

void MainWindow::saveSettings()
{
  QSettings settings(configFilePath(), QSettings::IniFormat);
  settings.setFallbacksEnabled(false);
  settings.setValue("profile/nickname", nickname_);
  settings.setValue("game/directory", gameDirectory_);
  settings.beginWriteArray("servers", static_cast<int>(servers_.size()));
  for (std::size_t index = 0; index < servers_.size(); ++index)
    {
      settings.setArrayIndex(static_cast<int>(index));
      settings.setValue("name", servers_[index].name);
      settings.setValue("host", servers_[index].host);
      settings.setValue("port", servers_[index].port);
    }
  settings.endArray();
  settings.sync();
}

QPushButton *MainWindow::makeNavigationButton(const QString &text, int pageIndex)
{
  auto *button = new QPushButton(text);
  button->setObjectName("navButton");
  button->setCursor(Qt::PointingHandCursor);
  connect(button, &QPushButton::clicked, this, [this, pageIndex]() {
    pages_->setCurrentIndex(pageIndex);
  });
  return button;
}

void MainWindow::buildInterface()
{
  auto *central = new QWidget(this);
  auto *root = new QHBoxLayout(central);
  root->setContentsMargins(0, 0, 0, 0);
  root->setSpacing(0);

  auto *sidebar = new QFrame();
  sidebar->setObjectName("sidebar");
  sidebar->setFixedWidth(218);
  auto *sideLayout = new QVBoxLayout(sidebar);
  sideLayout->setContentsMargins(18, 24, 18, 18);
  sideLayout->setSpacing(10);

  auto *brand = new QLabel("OETM");
  brand->setObjectName("brand");
  auto *brandSub = new QLabel("OPEN EURO TRUCK MULTIPLAYER");
  brandSub->setObjectName("brandSub");
  sideLayout->addWidget(brand);
  sideLayout->addWidget(brandSub);
  sideLayout->addSpacing(28);
  sideLayout->addWidget(makeNavigationButton(tr("Overview"), 0));
  sideLayout->addWidget(makeNavigationButton(tr("Servers"), 1));
  sideLayout->addWidget(makeNavigationButton(tr("Settings"), 2));
  sideLayout->addStretch();

  auto *sideNote = makeMutedLabel("COMMUNITY · SELF-HOSTED");
  sideNote->setWordWrap(true);
  sideLayout->addWidget(sideNote);

  pages_ = new QStackedWidget();
  pages_->addWidget(buildHomePage());
  pages_->addWidget(buildServersPage());
  pages_->addWidget(buildSettingsPage());
  pages_->addWidget(buildSessionPage());

  root->addWidget(sidebar);
  root->addWidget(pages_, 1);
  setCentralWidget(central);
}

QWidget *MainWindow::buildHomePage()
{
  auto *page = new QWidget();
  auto *layout = new QVBoxLayout(page);
  layout->setContentsMargins(28, 26, 28, 26);
  layout->setSpacing(18);

  auto *title = new QLabel(tr("Welcome back"));
  title->setObjectName("pageTitle");
  layout->addWidget(title);

  banner_ = new BannerWidget();
  layout->addWidget(banner_);

  auto *description = new QLabel(
      tr("Add a community server, connect directly, and meet other drivers."));
  description->setObjectName("mutedLabel");
  layout->addWidget(description);

  auto *cards = new QHBoxLayout();
  auto *serverCard = new QFrame();
  serverCard->setObjectName("panel");
  auto *serverLayout = new QVBoxLayout(serverCard);
  serverLayout->addWidget(makeMutedLabel(tr("YOUR SERVERS")));
  serverCountLabel_ = new QLabel(QString::number(servers_.size()));
  serverCountLabel_->setStyleSheet("font-size:28px;font-weight:700;");
  serverLayout->addWidget(serverCountLabel_);
  serverLayout->addWidget(makeMutedLabel(tr("Saved community endpoints")));
  cards->addWidget(serverCard, 1);

  auto *statusCard = new QFrame();
  statusCard->setObjectName("panel");
  auto *statusLayout = new QVBoxLayout(statusCard);
  statusLayout->addWidget(makeMutedLabel(tr("CLIENT STATUS")));
  auto *statusText = new QLabel(tr("Ready to connect"));
  statusText->setStyleSheet("font-size:18px;font-weight:650;");
  statusLayout->addWidget(statusText);
  statusLayout->addWidget(makeMutedLabel(tr("Qt 6 · C++17 · Portable")));
  cards->addWidget(statusCard, 1);
  layout->addLayout(cards);

  auto *buttons = new QHBoxLayout();
  auto *addServer = makeActionButton(tr("Add server"));
  connect(addServer, &QPushButton::clicked, this, [this]() {
    showServerDialog();
    pages_->setCurrentIndex(1);
  });
  auto *manage = makeActionButton(tr("Manage servers"), "secondaryButton");
  connect(manage, &QPushButton::clicked, this, [this]() {
    pages_->setCurrentIndex(1);
  });
  auto *settings = makeActionButton(tr("Game settings"), "secondaryButton");
  connect(settings, &QPushButton::clicked, this, [this]() {
    pages_->setCurrentIndex(2);
  });
  buttons->addWidget(addServer);
  buttons->addWidget(manage);
  buttons->addWidget(settings);
  buttons->addStretch();
  layout->addLayout(buttons);
  layout->addStretch();
  return page;
}

QWidget *MainWindow::buildServersPage()
{
  auto *page = new QWidget();
  auto *layout = new QVBoxLayout(page);
  layout->setContentsMargins(28, 26, 28, 26);
  layout->setSpacing(14);

  auto *title = new QLabel(tr("Community servers"));
  title->setObjectName("pageTitle");
  layout->addWidget(title);
  layout->addWidget(makeMutedLabel(
      tr("Save more than one server. Select an entry and connect with its IP address and port.")));

  serverTable_ = new QTableWidget(0, 3);
  serverTable_->setHorizontalHeaderLabels(
      {tr("Server name"), tr("Address"), tr("Port")});
  serverTable_->horizontalHeader()->setSectionResizeMode(0, QHeaderView::Stretch);
  serverTable_->horizontalHeader()->setSectionResizeMode(1, QHeaderView::Stretch);
  serverTable_->horizontalHeader()->setSectionResizeMode(2, QHeaderView::ResizeToContents);
  serverTable_->setSelectionBehavior(QAbstractItemView::SelectRows);
  serverTable_->setSelectionMode(QAbstractItemView::SingleSelection);
  serverTable_->setEditTriggers(QAbstractItemView::NoEditTriggers);
  serverTable_->verticalHeader()->setVisible(false);
  layout->addWidget(serverTable_, 1);

  auto *buttons = new QHBoxLayout();
  auto *add = makeActionButton(tr("Add server"));
  auto *edit = makeActionButton(tr("Edit"), "secondaryButton");
  auto *remove = makeActionButton(tr("Remove"), "secondaryButton");
  auto *connectButton = makeActionButton(tr("Connect"));
  buttons->addWidget(add);
  buttons->addWidget(edit);
  buttons->addWidget(remove);
  buttons->addStretch();
  buttons->addWidget(connectButton);
  layout->addLayout(buttons);

  connect(add, &QPushButton::clicked, this, [this]() { showServerDialog(); });
  connect(edit, &QPushButton::clicked, this, [this]() {
    const int row = serverTable_->currentRow();
    if (row >= 0)
      showServerDialog(row);
  });
  connect(remove, &QPushButton::clicked, this, [this]() {
    const int row = serverTable_->currentRow();
    if (row < 0 || row >= static_cast<int>(servers_.size()))
      return;
    servers_.erase(servers_.begin() + row);
    saveSettings();
    refreshServerTable();
  });
  connect(connectButton, &QPushButton::clicked,
          this, [this]() { connectToSelectedServer(); });
  connect(serverTable_, &QTableWidget::cellDoubleClicked,
          this, [this](int, int) { connectToSelectedServer(); });

  refreshServerTable();
  return page;
}

QWidget *MainWindow::buildSettingsPage()
{
  auto *page = new QWidget();
  auto *layout = new QVBoxLayout(page);
  layout->setContentsMargins(28, 26, 28, 26);
  layout->setSpacing(16);

  auto *title = new QLabel(tr("Settings"));
  title->setObjectName("pageTitle");
  layout->addWidget(title);

  auto *gamePanel = new QFrame();
  gamePanel->setObjectName("panel");
  auto *gameLayout = new QVBoxLayout(gamePanel);
  auto *gameTitle = new QLabel(tr("Euro Truck Simulator 2"));
  gameTitle->setStyleSheet("font-size:17px;font-weight:650;");
  gameLayout->addWidget(gameTitle);
  gameLayout->addWidget(makeMutedLabel(
      tr("Choose the game installation directory. The launcher checks common executable paths.")));

  auto *pathRow = new QHBoxLayout();
  gamePathEdit_ = new QLineEdit(gameDirectory_);
  gamePathEdit_->setPlaceholderText(tr("Select your ETS2 installation directory"));
  auto *browse = makeActionButton(tr("Browse…"), "secondaryButton");
  pathRow->addWidget(gamePathEdit_, 1);
  pathRow->addWidget(browse);
  gameLayout->addLayout(pathRow);
  auto *launch = makeActionButton(tr("Launch ETS2"));
  gameLayout->addWidget(launch, 0, Qt::AlignLeft);
  layout->addWidget(gamePanel);

  auto *profilePanel = new QFrame();
  profilePanel->setObjectName("panel");
  auto *profileLayout = new QVBoxLayout(profilePanel);
  profileLayout->addWidget(new QLabel(tr("Driver profile")));
  nicknameEdit_ = new QLineEdit(nickname_);
  nicknameEdit_->setPlaceholderText(tr("Your multiplayer nickname"));
  profileLayout->addWidget(makeMutedLabel(tr("Nickname shown to other connected players.")));
  profileLayout->addWidget(nicknameEdit_);
  layout->addWidget(profilePanel);

  auto *save = makeActionButton(tr("Save settings"));
  layout->addWidget(save, 0, Qt::AlignLeft);
  layout->addStretch();

  connect(browse, &QPushButton::clicked, this, [this]() { browseGamePath(); });
  connect(launch, &QPushButton::clicked, this, [this]() { launchGame(); });
  connect(save, &QPushButton::clicked, this, [this]() { saveGamePath(); });
  return page;
}

QWidget *MainWindow::buildSessionPage()
{
  auto *page = new QWidget();
  auto *layout = new QVBoxLayout(page);
  layout->setContentsMargins(28, 26, 28, 26);
  layout->setSpacing(12);

  auto *titleRow = new QHBoxLayout();
  auto *title = new QLabel(tr("Driving session"));
  title->setObjectName("pageTitle");
  connectionStatus_ = makeMutedLabel(tr("Not connected"));
  pingStatus_ = makeMutedLabel(tr("Ping: --"));
  titleRow->addWidget(title);
  titleRow->addStretch();
  titleRow->addWidget(connectionStatus_);
  titleRow->addSpacing(14);
  titleRow->addWidget(pingStatus_);
  layout->addLayout(titleRow);

  auto *instructions = new QLabel(
      tr("TAB (hold): player list   ·   Y: chat   ·   ESC: close panels"));
  instructions->setObjectName("mutedLabel");
  layout->addWidget(instructions);

  nearbyPanel_ = new QFrame();
  nearbyPanel_->setObjectName("panel");
  auto *nearbyLayout = new QVBoxLayout(nearbyPanel_);
  auto *nearbyTitle = new QLabel(tr("Online players"));
  nearbyTitle->setStyleSheet("font-weight:650;");
  nearbyLayout->addWidget(nearbyTitle);
  nearbyList_ = new QListWidget();
  nearbyList_->setMaximumHeight(190);
  nearbyLayout->addWidget(nearbyList_);
  layout->addWidget(nearbyPanel_);
  nearbyPanel_->hide();

  auto *sessionPanel = new QFrame();
  sessionPanel->setObjectName("panel");
  auto *sessionLayout = new QVBoxLayout(sessionPanel);
  auto *sessionTitle = new QLabel(tr("Session"));
  sessionTitle->setStyleSheet("font-size:17px;font-weight:650;");
  sessionLayout->addWidget(sessionTitle);
  sessionLayout->addWidget(makeMutedLabel(
      tr("The network session is ready. The ETS2 in-game bridge is a separate development milestone.")));
  auto *disconnect = makeActionButton(tr("Disconnect"), "secondaryButton");
  connect(disconnect, &QPushButton::clicked, this, [this]() {
    if (socket_->state() != QAbstractSocket::UnconnectedState)
      {
        sendProtocolLine("BYE");
        socket_->disconnectFromHost();
      }
  });
  sessionLayout->addWidget(disconnect, 0, Qt::AlignLeft);
  layout->addWidget(sessionPanel);

  chatPanel_ = new QFrame();
  chatPanel_->setObjectName("panel");
  auto *chatLayout = new QVBoxLayout(chatPanel_);
  chatLayout->addWidget(new QLabel(tr("Chat")));
  chatOutput_ = new QTextEdit();
  chatOutput_->setReadOnly(true);
  chatOutput_->setMinimumHeight(150);
  chatLayout->addWidget(chatOutput_);
  chatInput_ = new QLineEdit();
  chatInput_->setPlaceholderText(tr("Message or /help"));
  chatLayout->addWidget(chatInput_);
  layout->addWidget(chatPanel_);
  chatPanel_->hide();

  connect(chatInput_, &QLineEdit::returnPressed,
          this, [this]() { sendChatInput(); });

  layout->addStretch();
  return page;
}

void MainWindow::refreshServerTable()
{
  if (!serverTable_)
    return;
  serverTable_->setRowCount(static_cast<int>(servers_.size()));
  if (serverCountLabel_)
    serverCountLabel_->setText(QString::number(servers_.size()));
  for (std::size_t index = 0; index < servers_.size(); ++index)
    {
      const auto &server = servers_[index];
      serverTable_->setItem(static_cast<int>(index), 0, new QTableWidgetItem(server.name));
      serverTable_->setItem(static_cast<int>(index), 1, new QTableWidgetItem(server.host));
      serverTable_->setItem(static_cast<int>(index), 2,
                            new QTableWidgetItem(QString::number(server.port)));
    }
}

void MainWindow::showServerDialog(int editRow)
{
  ServerProfile current;
  if (editRow >= 0 && editRow < static_cast<int>(servers_.size()))
    current = servers_[static_cast<std::size_t>(editRow)];

  ServerDialog dialog(current, this);
  if (dialog.exec() != QDialog::Accepted)
    return;

  ServerProfile result = dialog.profile();
  if (result.host.isEmpty())
    {
      QMessageBox::warning(this, tr("Invalid server"), tr("The server address cannot be empty."));
      return;
    }

  if (editRow >= 0 && editRow < static_cast<int>(servers_.size()))
    servers_[static_cast<std::size_t>(editRow)] = result;
  else
    servers_.push_back(result);

  saveSettings();
  refreshServerTable();
}

void MainWindow::connectToSelectedServer()
{
  const int row = serverTable_->currentRow();
  if (row < 0 || row >= static_cast<int>(servers_.size()))
    {
      QMessageBox::information(this, tr("Select a server"), tr("Add or select a server first."));
      return;
    }
  connectToServer(servers_[static_cast<std::size_t>(row)]);
}

void MainWindow::connectToServer(const ServerProfile &server)
{
  if (socket_->state() != QAbstractSocket::UnconnectedState)
    socket_->abort();

  const quint64 attempt = ++connectionAttempt_;
  connectionTimedOut_ = false;
  activeServerName_ = server.name;
  activeHost_ = server.host;
  activePort_ = server.port;
  playerId_ = 0;
  players_.clear();
  receiveBuffer_.clear();
  nearbyList_->clear();
  chatOutput_->clear();
  setNearbyPanelVisible(false);
  chatPanel_->hide();
  setConnectionStatus(tr("Connecting…"));
  appendChatLine(tr("Opening TCP connection to %1:%2").arg(server.host).arg(server.port));
  pages_->setCurrentIndex(3);
  socket_->connectToHost(server.host, server.port);
  QTimer::singleShot(12000, socket_, [this, attempt]() {
    if (attempt == connectionAttempt_
        && socket_->state() == QAbstractSocket::ConnectingState)
      {
        connectionTimedOut_ = true;
        socket_->abort();
      }
  });
  writeLog("Connecting to " + server.host + ":" + QString::number(server.port));
}

void MainWindow::sendProtocolLine(const QString &line)
{
  if (socket_->state() != QAbstractSocket::ConnectedState)
    return;
  const QByteArray bytes = line.toUtf8() + '\n';
  if (bytes.size() > 4097)
    {
      appendChatLine(tr("Message rejected: protocol line is too long."));
      return;
    }
  socket_->write(bytes);
}

void MainWindow::requestPlayerList()
{
  sendProtocolLine("LIST");
}

void MainWindow::handleServerLine(const QString &line)
{
  const QStringList fields = line.split('\t');
  if (fields.isEmpty())
    return;

  const QString type = fields[0];
  if (type == "WELCOME" && fields.size() >= 4)
    {
      bool validId = false;
      const quint32 acceptedId = fields[2].toUInt(&validId);
      if (!validId || acceptedId == 0)
        {
          writeLog("Server sent an invalid player identifier.");
          socket_->abort();
          return;
        }
      playerId_ = acceptedId;
      activeServerName_ = fields[3];
      setConnectionStatus(tr("Connected to %1").arg(activeServerName_));
      appendChatLine(tr("Connected as %1 · player ID %2").arg(nickname_).arg(playerId_));
      requestPlayerList();
      writeLog("Handshake accepted; player id " + QString::number(playerId_));
    }
  else if (type == "PLAYERS_BEGIN")
    {
      players_.clear();
      nearbyList_->clear();
    }
  else if (type == "PLAYER" && fields.size() >= 3)
    {
      bool validId = false;
      const quint32 id = fields[1].toUInt(&validId);
      if (validId && id != 0)
        {
          players_.insert(id, fields[2]);
          nearbyList_->addItem(QString("#%1  %2").arg(id).arg(fields[2]));
        }
    }
  else if (type == "PLAYERS_END")
    {
      if (nearbyList_->count() == 0)
        nearbyList_->addItem(tr("No other drivers are online."));
    }
  else if (type == "JOIN" && fields.size() >= 3)
    {
      bool validId = false;
      const quint32 id = fields[1].toUInt(&validId);
      if (!validId || id == 0)
        return;
      players_.insert(id, fields[2]);
      appendChatLine(tr("%1 joined the server.").arg(fields[2]));
      if (tabHeld_)
        {
          nearbyList_->clear();
          for (auto it = players_.cbegin(); it != players_.cend(); ++it)
            nearbyList_->addItem(QString("#%1  %2").arg(it.key()).arg(it.value()));
        }
    }
  else if (type == "LEAVE" && fields.size() >= 2)
    {
      bool validId = false;
      const quint32 id = fields[1].toUInt(&validId);
      if (!validId || id == 0)
        return;
      const QString name = players_.take(id);
      appendChatLine(name.isEmpty()
          ? tr("A driver left the server.")
          : tr("%1 left the server.").arg(name));
      if (tabHeld_)
        {
          nearbyList_->clear();
          for (auto it = players_.cbegin(); it != players_.cend(); ++it)
            nearbyList_->addItem(QString("#%1  %2").arg(it.key()).arg(it.value()));
          if (nearbyList_->count() == 0)
            nearbyList_->addItem(tr("No other drivers are online."));
        }
    }
  else if (type == "CHAT" && fields.size() >= 4)
    appendChatLine(QString("[%1] %2: %3").arg(fields[1], fields[2], fields.mid(3).join("\t")));
  else if (type == "PONG" && fields.size() >= 2)
    {
      bool valid = false;
      const qint64 sentAt = fields[1].toLongLong(&valid);
      const qint64 now = pingClock_.elapsed();
      if (valid && sentAt >= 0 && sentAt <= now)
        pingStatus_->setText(tr("Ping: %1 ms").arg(now - sentAt));
    }
  else if (type == "ERROR" && fields.size() >= 2)
    {
      setConnectionStatus(tr("Server error: %1").arg(fields[1]));
      appendChatLine(tr("Server error: %1").arg(fields[1]));
    }
  else if (type == "STATE")
    {
      // Remote vehicle states will be consumed by the future ETS2 game bridge.
      // 远端车辆状态将在后续 ETS2 游戏桥接模块中使用。
    }
}

void MainWindow::appendChatLine(const QString &line)
{
  if (chatOutput_)
    chatOutput_->append(line.toHtmlEscaped());
}

void MainWindow::sendChatInput()
{
  const QString text = cleanProtocolField(chatInput_->text());
  chatInput_->clear();
  if (text.isEmpty())
    return;

  if (text.toUtf8().size() > 500)
    {
      appendChatLine(tr("Message rejected: the server limit is 500 UTF-8 bytes."));
      return;
    }

  if (text.startsWith('/'))
    {
      executeChatCommand(text);
      return;
    }

  sendProtocolLine("CHAT\t" + text);
}

void MainWindow::executeChatCommand(const QString &command)
{
  const QStringList parts = command.split(' ', Qt::SkipEmptyParts);
  const QString action = parts.value(0).toLower();

  if (action == "/help")
    appendChatLine(tr("Commands: /help, /who, /ping, /server, /me <text>, /clear"));
  else if (action == "/who")
    {
      if (players_.isEmpty())
        appendChatLine(tr("No other drivers are listed."));
      else
        for (auto it = players_.cbegin(); it != players_.cend(); ++it)
          appendChatLine(QString("#%1  %2").arg(it.key()).arg(it.value()));
    }
  else if (action == "/ping")
    {
      const qint64 sentAt = pingClock_.elapsed();
      sendProtocolLine("PING\t" + QString::number(sentAt));
      appendChatLine(tr("Ping request sent."));
    }
  else if (action == "/server")
    appendChatLine(tr("Server: %1 (%2:%3)").arg(activeServerName_, activeHost_).arg(activePort_));
  else if (action == "/me")
    {
      const QString actionText = parts.mid(1).join(' ');
      if (!actionText.isEmpty())
        sendProtocolLine("CHAT\t* " + nickname_ + " " + cleanProtocolField(actionText));
    }
  else if (action == "/clear")
    chatOutput_->clear();
  else
    appendChatLine(tr("Unknown command. Type /help for the command list."));
}

void MainWindow::setConnectionStatus(const QString &status)
{
  if (connectionStatus_)
    connectionStatus_->setText(status);
}

void MainWindow::setNearbyPanelVisible(bool visible)
{
  if (!nearbyPanel_)
    return;

  if (!visible && nearbyPanel_->isVisible())
    {
      QWidget *focus = QApplication::focusWidget();
      const bool focusWasInPanel = focus
          && (focus == nearbyPanel_ || nearbyPanel_->isAncestorOf(focus));
      nearbyPanel_->hide();
      if (focusWasInPanel)
        setFocus(Qt::OtherFocusReason);
      return;
    }

  nearbyPanel_->setVisible(visible);
  if (visible)
    {
      nearbyList_->clear();
      for (auto it = players_.cbegin(); it != players_.cend(); ++it)
        nearbyList_->addItem(QString("#%1  %2").arg(it.key()).arg(it.value()));
      if (nearbyList_->count() == 0)
        nearbyList_->addItem(tr("No other drivers are online."));
    }
}

void MainWindow::keyPressEvent(QKeyEvent *event)
{
  const bool inSession = pages_ && pages_->currentIndex() == 3;
  if (inSession && socket_ && socket_->state() == QAbstractSocket::ConnectedState)
    {
      if (event->key() == Qt::Key_Tab)
        {
          if (!event->isAutoRepeat())
            {
              tabHeld_ = true;
              setNearbyPanelVisible(true);
            }
          event->accept();
          return;
        }
      if (event->key() == Qt::Key_Y && !event->isAutoRepeat())
        {
          chatPanel_->setVisible(!chatPanel_->isVisible());
          if (chatPanel_->isVisible())
            chatInput_->setFocus();
          event->accept();
          return;
        }
      if (event->key() == Qt::Key_Escape)
        {
          tabHeld_ = false;
          setNearbyPanelVisible(false);
          chatPanel_->hide();
          event->accept();
          return;
        }
    }
  QMainWindow::keyPressEvent(event);
}

void MainWindow::keyReleaseEvent(QKeyEvent *event)
{
  if (event->key() == Qt::Key_Tab && tabHeld_)
    {
      if (!event->isAutoRepeat())
        {
          tabHeld_ = false;
          setNearbyPanelVisible(false);
        }
      event->accept();
      return;
    }
  QMainWindow::keyReleaseEvent(event);
}

bool MainWindow::eventFilter(QObject *watched, QEvent *event)
{
  // A released TAB event can be lost when the user alt-tabs away.
  // 切换窗口时可能收不到 TAB 松开事件，因此主动重置按键状态。
  if (event->type() == QEvent::ApplicationDeactivate
      || (watched == this && event->type() == QEvent::WindowDeactivate))
    {
      tabHeld_ = false;
      setNearbyPanelVisible(false);
    }

  QWidget *target = qobject_cast<QWidget *>(watched);
  if (!target || (target != this && !isAncestorOf(target)))
    return QMainWindow::eventFilter(watched, event);

  // Centralize hotkeys so they work even when a child widget has focus.
  // 统一在事件过滤器处理热键，避免焦点位于子控件时 TAB/Y 失效。
  if (pages_ && pages_->currentIndex() == 3 && socket_
      && socket_->state() == QAbstractSocket::ConnectedState)
    {
      if (event->type() == QEvent::KeyPress)
        {
          auto *key = static_cast<QKeyEvent *>(event);
          if (key->key() == Qt::Key_Tab)
            {
              if (!key->isAutoRepeat())
                {
                  tabHeld_ = true;
                  setNearbyPanelVisible(true);
                }
              key->accept();
              return true;
            }
          if (key->key() == Qt::Key_Y && !key->isAutoRepeat()
              && QApplication::focusWidget() != chatInput_)
            {
              chatPanel_->setVisible(!chatPanel_->isVisible());
              if (chatPanel_->isVisible())
                chatInput_->setFocus();
              key->accept();
              return true;
            }
          if (key->key() == Qt::Key_Escape)
            {
              tabHeld_ = false;
              setNearbyPanelVisible(false);
              chatPanel_->hide();
              key->accept();
              return true;
            }
        }
      else if (event->type() == QEvent::KeyRelease)
        {
          auto *key = static_cast<QKeyEvent *>(event);
          if (key->key() == Qt::Key_Tab)
            {
              if (!key->isAutoRepeat())
                {
                  tabHeld_ = false;
                  setNearbyPanelVisible(false);
                }
              key->accept();
              return true;
            }
        }
    }

  // A right-click is delivered only to the visible TAB player panel.
  // 鼠标右键只允许作用于已显示的 TAB 玩家列表及其子控件。
  const QEvent::Type type = event->type();
  if (type == QEvent::MouseButtonPress || type == QEvent::MouseButtonRelease
      || type == QEvent::MouseButtonDblClick)
    {
      auto *mouse = static_cast<QMouseEvent *>(event);
      if (mouse->button() == Qt::RightButton)
        {
          const bool insidePlayerPanel = nearbyPanel_
              && (target == nearbyPanel_ || nearbyPanel_->isAncestorOf(target));
          const bool allowed = tabHeld_ && nearbyPanel_
              && nearbyPanel_->isVisible() && insidePlayerPanel;
          if (!allowed)
            return true;

          // Right-click selects a player only while the TAB panel is visible.
          // 只有 TAB 面板显示时，右键才会聚焦并选择玩家条目。
          if (type == QEvent::MouseButtonPress)
            {
              nearbyList_->setFocus(Qt::MouseFocusReason);
              const QPoint listPosition =
                  nearbyList_->mapFromGlobal(mouse->globalPosition().toPoint());
              if (QListWidgetItem *item = nearbyList_->itemAt(listPosition))
                nearbyList_->setCurrentItem(item);
              event->accept();
              return true;
            }
          return true;
        }
    }

  return QMainWindow::eventFilter(watched, event);
}

void MainWindow::mousePressEvent(QMouseEvent *event)
{
  if (event->button() == Qt::RightButton
      && tabHeld_ && nearbyPanel_ && nearbyPanel_->isVisible())
    {
      nearbyList_->setFocus();
      event->accept();
      return;
    }
  QMainWindow::mousePressEvent(event);
}

void MainWindow::saveGamePath()
{
  gameDirectory_ = gamePathEdit_->text().trimmed();
  const QString enteredNickname =
      limitUtf8Bytes(cleanProtocolField(nicknameEdit_->text()), 32);
  if (!enteredNickname.isEmpty())
    nickname_ = enteredNickname;
  saveSettings();
  QMessageBox::information(this, tr("Settings saved"),
                           tr("Settings have been saved beside the client executable."));
}

void MainWindow::browseGamePath()
{
  const QString directory = QFileDialog::getExistingDirectory(
      this, tr("Select ETS2 installation directory"), gamePathEdit_->text());
  if (!directory.isEmpty())
    gamePathEdit_->setText(directory);
}

void MainWindow::launchGame()
{
  const QString directory = gamePathEdit_->text().trimmed();
  if (directory.isEmpty())
    {
      QMessageBox::warning(this, tr("Game directory missing"),
                           tr("Select the Euro Truck Simulator 2 directory first."));
      return;
    }

  const QDir root(directory);
  const QStringList candidates = {
    root.filePath("eurotrucks2.exe"),
    root.filePath("bin/win_x64/eurotrucks2.exe"),
    root.filePath("bin/win_x86/eurotrucks2.exe"),
    root.filePath("bin/linux_x64/eurotrucks2"),
    root.filePath("bin/linux_x86/eurotrucks2"),
    root.filePath("Euro Truck Simulator 2.app/Contents/MacOS/eurotrucks2"),
    root.filePath("Contents/MacOS/eurotrucks2")
  };

  QString executable;
  for (const QString &candidate : candidates)
    if (QFileInfo::exists(candidate) && QFileInfo(candidate).isFile())
      {
        executable = candidate;
        break;
      }

  if (executable.isEmpty())
    {
      QMessageBox::warning(this, tr("Game executable not found"),
          tr("No common ETS2 executable was found. Check the selected installation directory."));
      return;
    }

  gameDirectory_ = directory;
  saveSettings();
  if (!QProcess::startDetached(executable, {}, directory))
    QMessageBox::warning(this, tr("Launch failed"), tr("The game process could not be started."));
}

void MainWindow::loadRemoteArtwork(const QString &url)
{
  const QUrl imageUrl(url);
  if (!imageUrl.isValid()
      || (imageUrl.scheme() != "https" && imageUrl.scheme() != "http"))
    return;

  QNetworkRequest request(imageUrl);
  request.setAttribute(QNetworkRequest::RedirectPolicyAttribute,
                       QNetworkRequest::NoLessSafeRedirectPolicy);

  QNetworkReply *reply = network_->get(request);
  constexpr qsizetype maximumArtworkSize = 12 * 1024 * 1024;
  constexpr qint64 maximumArtworkPixels = 33554432;
  auto imageData = std::make_shared<QByteArray>();
  reply->setReadBufferSize(maximumArtworkSize);

  // Stream the image into a bounded buffer; do not trust a remote Content-Length.
  // 图片采用有上限的流式读取，不信任远端提供的 Content-Length。
  connect(reply, &QNetworkReply::readyRead, this, [reply, imageData]() {
    imageData->append(reply->readAll());
    if (imageData->size() > maximumArtworkSize)
      reply->abort();
  });

  // Prevent an unreachable image host from keeping a request open forever.
  // 远端图片服务器无响应时，12 秒后终止请求。
  QTimer::singleShot(12000, reply, &QNetworkReply::abort);

  connect(reply, &QNetworkReply::finished, this,
          [this, reply, imageData]() {
    imageData->append(reply->readAll());
    if (reply->error() == QNetworkReply::NoError
        && imageData->size() <= maximumArtworkSize)
      {
        // Reject oversized dimensions before decoding to avoid image bombs.
        // 解码前检查图像尺寸，避免压缩图片展开后占用异常内存。
        QBuffer buffer(imageData.get());
        buffer.open(QIODevice::ReadOnly);
        QImageReader reader(&buffer);
        const QSize imageSize = reader.size();
        const qint64 pixels = static_cast<qint64>(imageSize.width())
            * static_cast<qint64>(imageSize.height());
        if (imageSize.isValid() && imageSize.width() <= 8192
            && imageSize.height() <= 8192
            && pixels > 0 && pixels <= maximumArtworkPixels)
          {
            const QImage image = reader.read();
            if (!image.isNull())
              banner_->setArtwork(QPixmap::fromImage(image));
          }
      }
    reply->deleteLater();
  });
}

void MainWindow::writeLog(const QString &message)
{
  QFile file(dataFilePath());
  if (!file.open(QIODevice::WriteOnly | QIODevice::Append | QIODevice::Text))
    return;
  const QString line = QDateTime::currentDateTime().toString(Qt::ISODate)
      + " " + message + "\n";
  file.write(line.toUtf8());
}
