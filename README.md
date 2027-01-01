# Galeed

中文 | [English](README.en.md)

版本 0.1.6

Galeed 是一个本机桌面应用，是 Galeed 协议的判官工作台。一个应用里有三个席位：判官公布约法，接约法所声明场所上的案件，作出裁决，并把任务派遣给验证人；行会公布本会判官的名单，审查成员，为场所承接合议；验证人办判官派遣的任务，签出门凭证，写报告并签名。每个席位有自己的密钥和一本签名的、只增不改的账本，账本经一笔交易锚定到以太坊链上的登记合约；拿到约法、裁决、名单、凭证或报告的人，在任何一台机器上都能自己对着链核对。

命令行 `galeed` 自己就能做窗口做的事：各席位的工作、密钥库里的身份与密钥、本机记录和读链，一个动作一个动词，每次运行在标准输出上答一个规范 JSON；只有改口令或找回口令、从整机备份恢复，以及自动锁定、刷新周期、语言和外观这几样窗口才有；没有窗口的机器上，密钥库由 `vault-init` 建。带 `--home` 时，动词交给正在运行、已解锁的桌面经它的本地门去做，命令行不持密钥、不要口令，窗口随即显示做了什么；在应用的「设置 > 命令行与 AI 控制」里打开「经凭据操作」之后，命令行凭桌面写下的凭据与各程序自己的一把程序钥（环境变量 `GALEED_DESK_CLI_PASS`）直接读写桌面封存的数据，桌面开不开都行。`galeed mcp` 让 AI 应用经模型上下文协议（MCP）调用这些动词：每一次工具调用就是命令行的一个动词，走的是同样两条路，不另开权限，任何工具都不收私钥；接入配置在「设置 > 命令行与 AI 控制」的「接入 AI 应用」复制。

> `main` 分支是开发中的版本，稳定版在 [`stable`](https://github.com/kaptonia/galeed/tree/stable) 分支与[发布页](https://github.com/kaptonia/galeed/releases)。

## 下载

0.1.6 的安装包（[发布页](https://github.com/kaptonia/galeed/releases/tag/v0.1.6)）：

| 平台 | 下载 |
|---|---|
| macOS（Apple 芯片，macOS 11 起） | [`GALEED-0.1.6-macos-arm64.dmg`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-macos-arm64.dmg) · [`.pkg` 安装包](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-macos-arm64.pkg) |
| Windows 10 / 11（x86_64） | [`GALEED-0.1.6-windows-x86_64.msi`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-windows-x86_64.msi) · [`zip`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-windows-x86_64.zip) |
| Linux（x86_64，glibc 2.31 起） | [`galeed-desk_0.1.6_amd64.deb`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-desk_0.1.6_amd64.deb) · [`AppImage`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/GALEED-0.1.6-x86_64.AppImage) |
| Linux 服务器（只有命令行，x86_64 / aarch64） | [`galeed-0.1.6-linux-x86_64-musl.tar.gz`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-0.1.6-linux-x86_64-musl.tar.gz) · [`galeed-0.1.6-linux-aarch64-musl.tar.gz`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-0.1.6-linux-aarch64-musl.tar.gz) |
| 源码 | [`galeed-0.1.6-src.tar.gz`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/galeed-0.1.6-src.tar.gz) |

最新预览版 [`0.1.6.1`](https://github.com/kaptonia/galeed/releases/tag/v0.1.6.1)（未锚定）。

下载后先用 [`SHA256SUMS.txt`](https://github.com/kaptonia/galeed/releases/download/v0.1.6/SHA256SUMS.txt) 核对 SHA-256，再按下文「安装」一节安装。

## 平台

- Apple 芯片的 macOS（提供 `.dmg` 与 `.pkg` 安装包）
- x86_64 的 Linux（提供 `.deb` 与 AppImage 安装包）
- x86_64 与 aarch64 的 Linux 服务器（提供只有命令行的静态包，不含窗口）
- x86_64 的 Windows 10 与 11（提供 `.msi` 安装包与 zip 包）

每次推到 `main` 和每个合并请求，都在 macOS、Linux 与 Windows 上以 release 构建跑 `cargo build` 与 `cargo test --workspace`（`.github/workflows/test.yml`）；在 Windows 实机上走过之前，Windows 一格还不要求通过。

## 网络

出厂认四条链：以太坊主网、Sepolia 测试网、OP Mainnet 与 Base，也可以接自定义的链（登记合约与换钥簿在那条链上检测过才收）。各条链用同样的两份合约，地址相同：

- 登记合约 `GaleedRegistry`：`0x5dA2894FC5260832330305f50F948401b3C904d8`（工厂与盐固定，运行时 codeHash `0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443`）。账本的锚、判官文件、行会名单、名片与约法都发到这里。
- 换钥簿 `GaleedSuccessionBook`：`0x3db7c505dd25361f1a66f6c5bd96b48df27f668c`（经公共的 CREATE2 部署器部署，运行时 codeHash `0xdb3293b42187b8b7270e62d5eaafee45af02c9caf3a0c8fe376cb4195f2f6aca`）。席位换钥在这里登记，读者凭它认出一个地址的现行钥。

| 网络 | 链号 | 登记合约起始区块 | 换钥簿起始区块 | 出厂节点 |
|---|---|---|---|---|
| 以太坊主网 | 1 | 26496122 | 26387027 | `https://rpc.mevblocker.io`<br>`https://ethereum-rpc.publicnode.com`<br>`https://1rpc.io/eth`<br>`https://mainnet.gateway.tenderly.co` |
| Sepolia 测试网 | 11155111 | 11936067 | 11998635 | `https://rpc.sepolia.ethpandaops.io`<br>`https://ethereum-sepolia-rpc.publicnode.com`<br>`https://sepolia.drpc.org`<br>`https://sepolia.gateway.tenderly.co` |
| OP Mainnet | 10 | 160086536 | 159372716 | `https://mainnet.optimism.io`<br>`https://optimism-rpc.publicnode.com`<br>`https://1rpc.io/op`<br>`https://optimism.gateway.tenderly.co` |
| Base | 8453 | 70877419 | 70877371 | `https://mainnet.base.org`<br>`https://base-rpc.publicnode.com`<br>`https://1rpc.io/base`<br>`https://base.gateway.tenderly.co` |

每个家建立时定一条账本根链（首次启动向导的选席一步选「以太坊主网」或「自定义」，或打开「测试模式」钉在 Sepolia；「新建身份」「导入密钥」的单上同此；命令行不给 `--chain` 即以太坊主网），此后不换：链号、登记合约与起始区块随那条链，界面与命令行都改不了。之后可以在「设置 > 网络」「添加网络」添链（预置 OP Mainnet 与 Base，或检测过两份合约的自定义链），这个家已有的约法、判官文件、名单与名片照搬过去（新链上自动找不到的场所与币，判官席在添加时补填，或添链后在约法页「添加到 …」补），此后各条链同读同发；添过的网络不能移除，测试模式的家只能添加自定义链。一台机器上可以有建在不同链上的家，各属自己的身份。

每个预置网络配四个来自不同提供方的公共节点，读链时互相核对，卡上写明「N 个节点一致」或「仅 1 个节点响应,无法交叉核对」。以太坊主网、Sepolia、OP Mainnet 与 Base 另各预置一个日志索引节点：读日志先问它，它给的直接使用；某条记录哪一刻上的链由它一家说，条目内容仍由哈希与签名自证，金额与席位仍直接读合约。没有它或它不通时，日志由这些节点读。「设置 > 网络」里可以逐台增删 RPC 节点与日志索引节点，打开「REST API 模式」添加 Etherscan（V2 API）、Blockscout 一类的服务，调「节点最大请求数」（1 至 1000，默认 256），并设置代理（跟随系统代理（含自动配置脚本）、关闭代理或自定义代理：HTTP、HTTPS、SOCKS5、SOCKS4）。

在以太坊主网上发布与上链都花真实的 ETH 付 gas；想先试用，建家时打开「测试模式」（Sepolia）。要发交易的席位各需要一点 gas。

## 安装

0.1.6 提供 macOS、Linux 与 Windows 的安装包、Linux 服务器用的命令行包和 Windows 的 zip 包，每个包都附带第三方组件许可（macOS 在 `Galeed.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`，Linux 在 `/usr/share/doc/galeed-desk/THIRD-PARTY-LICENSES.txt`，Windows 在安装目录或解压出的文件夹里），应用内在「设置 > 关于」里也能看到。

**macOS。** 从 `.dmg` 安装 `Galeed.app`（拖进「应用程序」），或用 `.pkg` 安装包安装（它把应用装进 `/Applications`，把命令行装到 `/usr/local/bin/galeed`）。应用是自签的，未经 Apple 公证。从浏览器下载的文件带有 macOS 的隔离标记，系统会拒绝打开；在较新的 macOS 上，「系统设置 > 隐私与安全性」里的「仍要打开」也不一定有效。先用 `shasum -a 256 <文件>` 核对 SHA-256，再在「终端」里去掉隔离标记：

- 用 dmg：打开 dmg 之前先运行下面这条，再打开 dmg，把 `Galeed.app` 拖进「应用程序」：

  ```
  xattr -d com.apple.quarantine ~/Downloads/GALEED-0.1.6-macos-arm64.dmg
  ```

  如果已经拖进去了，改为运行：

  ```
  xattr -dr com.apple.quarantine /Applications/Galeed.app
  ```

- 用 pkg：先运行下面这条，再双击安装：

  ```
  xattr -d com.apple.quarantine ~/Downloads/GALEED-0.1.6-macos-arm64.pkg
  ```

命令里的路径按你实际下载的位置改。

要求 macOS 11 或更新。命令行在 `Galeed.app/Contents/MacOS/galeed`；用 pkg 安装时，装完即可在终端里敲 `galeed`；用 dmg 安装时，先把应用拖进「应用程序」，再在应用的「设置 > 命令行与 AI 控制」里打开「启用 galeed 命令」（它在 `/usr/local/bin` 放一个指向应用包内命令行的链接，需要时弹出 macOS 自己的管理员口令框），即可在终端里直接敲 `galeed`；直接从 dmg 里运行的应用不能启用。本机数据在 `~/.galeed-desk.d/`。

**Linux。** x86_64 用 `.deb` 或 AppImage。`.deb` 用于 Debian、Ubuntu 及其衍生版，用 `sudo apt install ./galeed-desk_0.1.6_amd64.deb` 安装，把窗口程序 `galeed-desk`（应用菜单里也有）与命令行 `galeed` 装进 `/usr/bin`，装完即可在终端里敲 `galeed`。AppImage 不用安装：`chmod +x GALEED-0.1.6-x86_64.AppImage` 之后直接运行，打开的是窗口程序；包里的命令行不直接暴露，「启用 galeed 命令」与「接入 AI 应用」在 AppImage 里也不可用，要用命令行请装 `.deb`；系统没有 FUSE 时加 `--appimage-extract-and-run` 运行。两者都要求 glibc 2.31 或更新（Ubuntu 20.04、Debian 11 起），包没有签名，先用 `sha256sum <文件>` 核对。系统文件对话框经由桌面门户，所以要装 `xdg-desktop-portal` 和一个后端，如 `xdg-desktop-portal-gtk`（`.deb` 把两者列为推荐依赖）；没有门户时，可以把文件直接拖进窗口。只有关掉 XWayland 的 GNOME 上，拖放到不了窗口，请用选档框。本机数据在 `~/.galeed-desk.d/`。

**Linux 服务器。** 没有图形界面的 x86_64 或 aarch64 机器用 `galeed-0.1.6-linux-<架构>-musl.tar.gz`：只有命令行 `galeed`，静态链接，不依赖系统库，先用 `sha256sum <文件>` 核对。`tar xzf galeed-0.1.6-linux-x86_64-musl.tar.gz` 解开后，把 `galeed-0.1.6-linux-x86_64-musl/galeed` 放进 `PATH`（如 `sudo install -m 755 galeed-0.1.6-linux-x86_64-musl/galeed /usr/local/bin/`）。先用 `galeed vault-init` 建密钥库，其后的动词用 `--passcode-file` 开库，见用户手册「没有窗口的机器」；`galeed mcp` 接 AI 应用。

Linux 也可以用 Nix 安装（自 0.1.5 起；x86_64 与 aarch64，要开着 flakes），由 Nix 从源码编译：`nix profile install github:kaptonia/galeed/v0.1.6`，装上窗口程序 `galeed-desk` 与命令行 `galeed`；`nix run github:kaptonia/galeed/v0.1.6` 不安装、直接打开窗口。

**Windows。** x86_64 的 Windows 10 或 11 用安装包 `GALEED-0.1.6-windows-x86_64.msi` 或 `GALEED-0.1.6-windows-x86_64.zip`，先在 PowerShell 里用 `Get-FileHash <文件> -Algorithm SHA256` 核对 SHA-256。程序与安装包都没有签名，首次打开时 Windows 会提示「Windows 已保护你的电脑」，按「更多信息」再按「仍要运行」。Windows 11 开着「智能应用控制」时，未签名的程序会被直接拦下、不能单独放行，要先在「Windows 安全中心 › 应用和浏览器控制 › 智能应用控制设置」里关掉它。安装包：双击安装，可为所有用户（装进 `Program Files\Galeed`，要管理员权限）或只为自己装，开始菜单添「Galeed」；「附加任务」页的「添加到 PATH」与「创建桌面快捷方式」默认都勾上。勾了「添加到 PATH」，之后新开的终端可直接敲 `galeed`，应用里「启用 galeed 命令」显示「已由安装包提供」；没勾的，它显示命令没有加入 PATH、重新运行安装包可添加。升级直接装新版，低版本装不到高版本之上；在「设置 › 应用」里卸载。zip 包：解压到任意文件夹，双击 `galeed-desk.exe` 即开，命令行是同一文件夹里的 `galeed.exe`（要在终端里运行，双击它会打印用法后立刻关掉），不需另装运行库；升级时用新版的文件夹替换旧的；不加开始菜单项和桌面快捷方式；要在任何终端里直接敲 `galeed`，在应用的「设置 > 命令行与 AI 控制」里打开「启用 galeed 命令」，它把命令行所在的文件夹加进本用户的 `PATH`（不需管理员权限）。本机数据在 `%LOCALAPPDATA%\galeed-desk\`，卸载或删掉解压的文件夹都不会删掉它。

窗口程序不接受参数，带参数启动时不开窗，只说明原因；要处理文件，先打开窗口，再把文件拖进去。

用户手册在 [`docs/manual/`](docs/manual/)：同族共有的部分（[中文](docs/manual/MANUAL-zh.md)、[English](docs/manual/MANUAL-en.md)）与这一家自有的部分（[中文](docs/manual/DESK-zh.md)、[English](docs/manual/DESK-en.md)）。

各版本的更新见 [`CHANGELOG.md`](CHANGELOG.md)。

命令行的输出形状、退出码、拒因和参数见 [`CLI-SCHEMA.md`](CLI-SCHEMA.md)。

## 从源码构建

Rust 1.97.1（由 `rust-toolchain.toml` 钉定，rustup 会自动取用），2024 edition。

同一份源码在 macOS、Linux 与 Windows 上构建。在 Linux 上先装构建依赖（Debian / Ubuntu）：

```
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 \
  libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev \
  xdg-desktop-portal xdg-desktop-portal-gtk
```

然后构建：

```
cargo build --release
```

会产出两个程序：

| 程序 | 是什么 |
|---|---|
| `target/release/app` | 桌面窗口（在 macOS 上打包为 `Galeed.app`，在 Linux 上装为 `galeed-desk`，在 Windows 上为 `galeed-desk.exe`） |
| `target/release/galeed` | 命令行 |

构建还会产出几个小程序：账本存储与身份之面的检查入口 `gls`、`glf`，从 CHELEK 标准合约的构建件生成常量的 `chelek-extract`，以及打包工具 `galeed-pack`。

这样构建的窗口不发系统通知，提醒改写进数据目录里的 `notify.log`，或环境变量 `GALEED_DESK_NOTIFY_FILE` 指定的那个文件；打包脚本以 `--features app/system-notifier` 构建，提醒经系统自己的通知发出。

## 测试

```
cargo test --workspace
```

CI 以 release 构建跑测试（`cargo test --workspace --locked --release`），与发行的程序同一配置（整数溢出照查）。

## 打包

| 脚本 | 产出 |
|---|---|
| `packaging/macos/build.sh [--identity NAME]` | 装在 `.dmg` 里的 `Galeed.app` 和一个 `.pkg`（macOS；不给 `--identity` 即临时签名） |
| `packaging/macos/build.sh --app-only` | 只编译并排好 `dist/Galeed.app`，不签名（macOS） |
| `packaging/macos/build.sh --from-app <Galeed.app> [--identity NAME]` | 把上一条排好的应用签名，打成 `.dmg` 与 `.pkg`，不再编译 |
| `packaging/linux/build.sh` | 在 Linux 上本机构建：x86_64 出 `.deb` 和 AppImage；aarch64 只出 `.deb`（AppImage 一步因为没有这个架构的钉定运行时而报错停下）。另需 `dpkg-deb` 与 `mksquashfs` |
| `packaging/linux/cross-build.sh` | 在别的主机上用 zig 和 `cargo-zigbuild` 交叉打出同样的 Linux x86_64 包（glibc 2.31 起） |
| `packaging/linux/build-server.sh [x86_64\|aarch64]` | 服务器用的命令行：静态链接、不带窗口的 `galeed`，每个架构一个 `.tar.gz`，附 `SHA256SUMS-server-linux.txt`。需要 zig、`cargo-zigbuild` 与 python3 |
| `packaging/linux/check-packages.sh [--start] [<文件夹>]` | 核对打好的 Linux 包：校验和、有没有本机路径、AppImage 的运行时、所需的 glibc；加 `--start` 再实际安装并启动（Linux x86_64） |
| `cargo run --release --locked -p galeed-pack -- windows --out dist` | Windows x86_64 包的文件夹：窗口程序、命令行、许可，以及由这个文件夹做出的安装包 `.msi`（在 Windows 上用 MSVC 工具链构建，运行库静态链接；做安装包要 WiX 5.0.2 与它的 UI 扩展，不装可加 `--no-msi` 只排文件夹；`.github/workflows/package-windows.yml` 即调这一条） |
| `cargo run --release --locked -p galeed-pack -- windows-check --dist dist --out check` | 在这台 Windows 上装、重装、升级、拒降级、卸载安装包，分为整机与单用户两种，所见写进 `check/windows-check.json`（会改这台机器，打包工作流在一次性的机器上跑它） |

macOS 与 Linux 的包落在 `dist/`，各附一份 `SHA256SUMS-<系统>-<架构>.txt`；Windows 那一条命令排出文件夹 `dist/GALEED-<版本>-windows-x86_64/` 并由它做出 `dist/GALEED-<版本>-windows-x86_64.msi`，不打 zip，也不出校验和文件（发布页上的 zip 由这个文件夹压成）。每个包都带第三方许可声明（`THIRD-PARTY-LICENSES.txt`，按目标平台从 `Cargo.lock` 现生），不带构建机的用户名、属主、主机或系统版本。

## 目录

| 路径 | 内容 |
|---|---|
| `crates/galeed` | `galeed/1` 账本法的核：条目、规范字节、签名、审计，以及家族字面量 |
| `crates/galeed-papers` | `galeed.papers/1`：派遣书、出门凭证、报告、拒绝记录与门前判词 |
| `crates/galeed-roster` | `galeed.roster/1`：名单、继任与换钥簿、判官文件与行会约法、行会指针与报价 |
| `crates/galeed-payout` | `galeed.payout/1`：分成声明、客户注记、会费声明与中间人的同意书，声明的更换，席位的收款去处与核验结论 |
| `crates/galeed-read` | 供网页用的收款核验库：不联网，说明要取什么，由网页取来，与桌面用同一份代码核验 |
| `crates/galeed-venue` | `galeed.venue/1` 的唯一适配层：场所的读与调用、标准项的发现、按 codeHash 认部署 |
| `crates/galeed-evidence` | `courtevidence/2`：证据清单与摘要（两种字面都读）、后量子混合收件钥、收件钥的挑选、age 加密 |
| `crates/galeed-face` | 身份之面：名字、面形与钥之同意（建在随附的 ZIKARON 核上） |
| `crates/galeed-store` | 账本的盘上存储 |
| `crates/galeed-net` | 传输：到节点与 REST API 的 HTTP/HTTPS 问答、代理与代理配置脚本，经随附快照里的 ZIKARON 传输收发（TLS 配置只在那一处） |
| `crates/galeed-chain` | 链访问：JSON-RPC 与 REST API、多节点一致读、日志扫描、交易与回执 |
| `crates/galeed-scan` | 扫描：按依据扫锚、判词、重放、节点一致性 |
| `crates/galeed-anchor` | 登记合约的客户端与锚、判决证明包、codeHash 核对 |
| `crates/galeed-send` | 发件：出口闸、待上链批次、签发并等回执 |
| `crates/galeed-ethbridge` | 经官方桥在以太坊主网与各条 L2 之间存入、提取 ETH |
| `crates/galeed-casepost` | 一案之中当事人与判官之间签名的消息与文件，经收件站与文件站转送 |
| `crates/galeed-addrbook` | 地址簿：地址与备注名的存法、读法与改动 |
| `crates/galeed-together` | 各条链同时读、按链收答 |
| `crates/galeed-seal` | 应用与命令行共用的封存层：本机文件的加封、密钥库、命令行的凭据、交接与写者锁 |
| `crates/galeed-glue` | 应用与命令行共用的约定：本地门、单文件包、账本镜像 |
| `crates/galeed-os` | 随操作系统而异的几样：系统随机数、只本人可读写的文件、落盘同步、系统代理设置、机器目录的位置、「启用 galeed 命令」、应用与命令行之间的本地门 |
| `crates/galeed-cli` | 命令行 `galeed` 的动词、参数、答形与 MCP 服务 |
| `crates/galeed-pack` | 打包件：第三方许可声明生成器、让包里不带构建机信息的几步、Windows 包的构建与排布、Windows 安装包与它的安装自检、AppImage 运行时的核对 |
| `crates/galeed-ui` | 组件库与外观 |
| `crates/app` | 桌面应用 `app` 与命令行程序 `galeed`：三个席位的各页、密钥库与本机数据、设置 |
| `vendor/zikaron-crates` | ZIKARON 核心与读链层五个 crate 的冻结快照:身份之面、记录包与读链都建在它上面 |
| `base/docs/` | 产品实现的法文本 |
| `base/galeed-core/contracts/src/` | 登记合约 `GaleedRegistry`、换钥簿 `GaleedSuccessionBook` 与公共分账合约 `GaleedSplit` 的 Solidity 源码 |
| `packaging/` | macOS 与 Linux 的打包脚本与图标 |
| `docs/manual/` | 用户手册，中英两份，各分同族共有与本家自有两篇 |
| `FAMILY.md`、`family-components.json` | 与姊妹应用 ZIKARON、ERAVON 共用的组件及其版本 |
| `FAMILY-LITERALS.md` | 家族字面量登记：地址、代码摘要、签名域，编译时读入 |
| `settings.template.json` | 席位设置的模板 |

构建不按路径依赖 `base/`。

## 法

| 法 | 文件 |
|---|---|
| `galeed/1`（账本法：条目、规范字节、签名、审计、锚） | `base/docs/galeed-v1.md` |
| `galeed.papers/1`（派遣书、出门凭证、报告、拒绝记录，以及门前判词） | `base/docs/galeed-papers-v1.md` |
| `galeed.roster/1`、`galeed.guildcard/1`、`galeed.judge/1`、`galeed.guildamanah/1` 与换钥簿（登记法：名单、名片、判官文件、行会约法、继任） | `base/docs/galeed-roster-v1.md` |
| `galeed.venue/1`（场所接口） | `base/docs/galeed-venue-v1.md` |
| `galeed.payout/1`（收款法：中间人分成与会费的声明、核对与公共分账合约） | `base/docs/galeed-payout-v1.md` |
| `courtevidence/1`、`courtevidence/2`（证据清单与收件钥） | `base/docs/courtevidence-v1.md`、`base/docs/courtevidence-v2.md` |

## 许可

`base/` 下的规范文本、标准合约、一致性语料与参考实现，凡版权属 Kaptonia 的，由版权人 Kaptonia 以 CC0 1.0 放弃全部著作权及相关权利，归入公有领域，见 [`LICENSE-CC0`](LICENSE-CC0)；各档内若另有许可标注，此项放弃仍然适用。其中的第三方材料不在此列，保留其原有许可：`base/contracts/lib/forge-std`（Foundry 测试库）。`base/` 之外的代码与文档以 MIT 许可，见 [`LICENSE`](LICENSE)。

随附的字体保留各自的许可：Inter 与 JetBrains Mono（SIL Open Font License 1.1，`crates/galeed-ui/fonts/OFL-Inter.txt`、`OFL-JetBrainsMono.txt`），Noto Sans SC（SIL Open Font License 1.1，`OFL-NotoSansSC.txt`，在 macOS 以外的系统上内嵌）。BIP-39 英文助记词表（`crates/galeed/src/bip39-english.txt`，出自 BIP-39 规范，MIT）保留其原有许可。Rust 依赖与其他第三方组件的许可全文随每个安装包附带，应用的「设置 > 关于」里同样列出。
