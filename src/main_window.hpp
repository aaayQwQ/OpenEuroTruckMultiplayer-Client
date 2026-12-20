/*
 * Open Euro Truck Multiplayer — Main window
 * 主窗口、服务器管理、TCP 客户端以及基础 HUD 面板。
 *
 * Public and non-obvious interfaces use bilingual comments so contributors
 * who read English or Simplified Chinese can work on the same code.
 */

#ifndef OETM_MAIN_WINDOW_HPP
#define OETM_MAIN_WINDOW_HPP

#include <QByteArray>
#include <QElapsedTimer>
#include <QMainWindow>
#include <QMap>
#include <QPixmap>
#include <QString>
#include <QWidget>

#include <vector>

class BannerWidget;
class QLineEdit;
class QLabel;
class QListWidget;
class QPushButton;
class QStackedWidget;
class QTableWidget;
class QTextEdit;
class QTcpSocket;
class QTimer;
class QNetworkAccessManager;
class QFrame;

struct ServerProfile
{
  QString name;
  QString host;
  quint16 port = 27015;
};

class BannerWidget final : public QWidget
{
public:
  explicit BannerWidget(QWidget *parent = nullptr);
  void setArtwork(const QPixmap &artwork);

protected:
  void paintEvent(QPaintEvent *event) override;

private:
  QPixmap artwork_;
};

class MainWindow final : public QMainWindow
{
public:
  explicit MainWindow(QWidget *parent = nullptr);
  ~MainWindow() override = default;

protected:
  bool eventFilter(QObject *watched, QEvent *event) override;
  void keyPressEvent(QKeyEvent *event) override;
  void keyReleaseEvent(QKeyEvent *event) override;
  void mousePressEvent(QMouseEvent *event) override;

private:
  void loadSettings();
  void saveSettings();
  void buildInterface();
  QWidget *buildHomePage();
  QWidget *buildServersPage();
  QWidget *buildSettingsPage();
  QWidget *buildSessionPage();
  QPushButton *makeNavigationButton(const QString &text, int pageIndex);

  void refreshServerTable();
  void showServerDialog(int editRow = -1);
  void connectToSelectedServer();
  void connectToServer(const ServerProfile &server);
  void handleServerLine(const QString &line);
  void requestPlayerList();
  void sendProtocolLine(const QString &line);
  void appendChatLine(const QString &line);
  void sendChatInput();
  void executeChatCommand(const QString &command);
  void setConnectionStatus(const QString &status);
  void setNearbyPanelVisible(bool visible);
  void saveGamePath();
  void browseGamePath();
  void launchGame();
  void loadRemoteArtwork(const QString &url);
  void writeLog(const QString &message);

  QString applicationDirectory() const;
  QString configFilePath() const;
  QString dataFilePath() const;

  std::vector<ServerProfile> servers_;
  QString nickname_ = "Driver";
  QString gameDirectory_;
  QString activeServerName_;
  QString activeHost_;
  quint16 activePort_ = 27015;
  quint32 playerId_ = 0;
  QMap<quint32, QString> players_;
  QByteArray receiveBuffer_;
  bool tabHeld_ = false;
  bool connectionTimedOut_ = false;
  QElapsedTimer pingClock_;
  quint64 connectionAttempt_ = 0;

  QStackedWidget *pages_ = nullptr;
  QTableWidget *serverTable_ = nullptr;
  QListWidget *nearbyList_ = nullptr;
  QFrame *nearbyPanel_ = nullptr;
  QFrame *chatPanel_ = nullptr;
  QTextEdit *chatOutput_ = nullptr;
  QLineEdit *chatInput_ = nullptr;
  QLineEdit *gamePathEdit_ = nullptr;
  QLineEdit *nicknameEdit_ = nullptr;
  QLabel *connectionStatus_ = nullptr;
  QLabel *pingStatus_ = nullptr;
  QLabel *serverCountLabel_ = nullptr;
  BannerWidget *banner_ = nullptr;
  QTcpSocket *socket_ = nullptr;
  QTimer *pingTimer_ = nullptr;
  QNetworkAccessManager *network_ = nullptr;
};

#endif // OETM_MAIN_WINDOW_HPP
