# Eurypha Architecture Draft

## 1. 项目定位

Eurypha 应当被定义为“传感器辅助主观验光开源平台”，不是“摄像头一拍就出正式处方”的黑盒。已有研究对健康眼、尤其是轻中度近视或近视散光的人群更乐观；2019 年的 MORE trial 认为 web-based 自测在健康眼、尤其轻度近视中有效且安全，2024–2026 的手机 far-point 路线也明确是通过测 far point 来估 refractive error；但在 keratoconus 这类复杂屈光状态中，同类 web-based refractive assessment 对 refractive error 的表现明显劣于 manifest refraction。

换句话说，Eurypha v1 应该明确只覆盖健康成人、以近视和规则近视散光为主，输出“估计值 + 置信区间 + 不可判定或建议线下复查”，而不是正式 prescription。

同样重要的是，系统字体大小、系统默认字号、网页字体都不应进入求解器主路径。它们只配当 metadata。真正用于估计的必须是 Eurypha 自己渲染的受控刺激：Tumbling E、Landolt C、gratings、astigmatic dial，以及可选的物理 pinhole / stenopeic slit。任意文本和代码字符串只适合做趣味演示，不适合做物理标定或反演主任务。阅读或文本任务对 blur 的响应本来就有自己的行为曲线，而近年的 through-focus / defocus 研究也强调 visual acuity 与 defocus 的关系受 higher-order aberrations 影响，不能拿随便一种文本任务替代标准 optotype 任务。

## 2. 总体架构：Rust core，薄适配层，研究模拟器独立

我建议整个仓库是一个 Cargo workspace monorepo。Workspace 天生就有共享 `Cargo.lock`、共享 `target` 目录、统一命令入口，以及根 `Cargo.toml` 集中管理 profile、lints 等能力；Cargo features 也很适合把 wasm、mobile、sim、slit 这类可选能力隔离开。

架构模式上，不要做“前端直接调一堆模型对象”。要做成：

- Functional core, imperative shell：光学、心理物理、求解器全部纯函数化、可重放。
- Ports and adapters / hexagonal architecture：摄像头、距离传感器、环境光、UI、文件系统全部在边界层；核心只吃标准化 observation。
- Typestate session machine：把 `Uncalibrated -> DisplayCalibrated -> Ready -> Running -> Completed` 这样的状态迁移做成类型约束，减少流程错用。
- Event-sourced trial log：每个 trial、每次校准、每次 posterior update 都落成不可变事件，保证可复现和可回放。

建议的目录可以直接定成这样：

```text
/
├─ Cargo.toml
├─ docs/
│  └─ eurypha-architecture-draft.md
├─ crates/
│  ├─ eurypha-core-units/      # Diopter, Mm, Deg, LogMAR, PupilMm 等强类型
│  ├─ eurypha-domain/          # RefractiveState, Trial, Calibration, Report
│  ├─ eurypha-display/         # 屏幕几何、刺激规范、角尺寸换算
│  ├─ eurypha-optics-analytic/ # 运行时低维模型
│  ├─ eurypha-optics-wave/     # 离线波动光学模拟器（FFT/PSF/OTF/MTF）
│  ├─ eurypha-psychophysics/   # psychometric functions, QUEST+, schedulers
│  ├─ eurypha-solver/          # Grid/Laplace/Particle solvers
│  ├─ eurypha-qc/              # 质量控制、终止规则、不可判定规则
│  ├─ eurypha-protocol/        # 稳定 JSON/CBOR schema 与版本兼容
│  ├─ eurypha-ffi/             # 对外稳定 API
│  └─ eurypha-wasm/            # WebAssembly 导出层
├─ apps/
│  ├─ eurypha-cli/             # 最先做，研究/回归/批处理入口
│  ├─ eurypha-web-lab/         # 浏览器研究客户端
│  ├─ eurypha-android/         # Android 客户端
│  └─ eurypha-ios/             # 后续，优先级低于 Android
├─ book/                       # mdBook：理论、架构、协议、贡献指南
├─ design/adr/                 # 架构决策记录
├─ fixtures/                   # 金标准样例、黄金输出
├─ benches/                    # 性能回归
└─ fuzz/                       # Fuzz targets
```

Web 端建议用 Rust core + `wasm-bindgen`；移动端建议 Rust core + `UniFFI`，把 Kotlin / Swift 适配层做得尽可能薄。`wasm-bindgen` 的定位就是高层 Rust/Wasm 与 JavaScript 交互，而 `UniFFI` 官方文档明确支持 Kotlin、Swift、Python 等多语言绑定。

## 3. 开源工程质量标准

Eurypha 的公开价值，不只是“能跑”，而是“别人敢信、敢改、敢复现”。所以工程标准必须一开始就立住。

Rust 代码风格直接跟社区默认：`rustfmt` + 默认 style guide，不自创格式；`clippy` 作为 hard gate；公共 API 按 Rust API Guidelines 写，要求 crate-level docs、每个公开项有示例、并为 fallible / unsafe API 写清 `Errors`、`Panics`、`Safety`。`rustdoc` 本身支持把文档示例当测试执行，所以文档和测试应合并维护，而不是两套文本。

CI 我会直接设成以下硬门槛：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo nextest` 跑单元/集成测试、`cargo test --doc` 跑 doctest、`criterion` 跑 solver / FFT / 渲染性能回归、`proptest` 跑属性测试、`cargo fuzz` 跑协议解析和数值边界、`cargo-deny` 查 advisories / licensing / 重复依赖、`cargo-vet` 做供应链审计，日志层统一用 `tracing`。

文档栈建议双轨：API 文档用 `rustdoc`；项目知识库用 `mdBook`。`mdBook` 本身就支持搜索、语法高亮、预处理器，也被 Rust 项目自己用于在线书籍。Eurypha 的 `book/` 应包括理论模型、协议、架构、校准流程、测试电池、贡献指南和验证报告。

再补三条硬规则。第一，核心 crates 禁止 `unsafe`；如果 FFI 或平台桥接必须 `unsafe`，只允许出现在边界 crate，并且每个 `unsafe fn` 都必须有 `# Safety` 文档。第二，所有数值核心都要可重放，随机种子、solver 版本、模型 hash、校准 hash 必须写入报告。第三，每个模型变更必须附带基准语料回归差分，也就是跑完公共 fixtures 后给出“哪些病例的 posterior 变了、为什么变”。这三条比“写得优雅”更重要。

## 4. 平台策略：Capability-first，不依赖某一个传感器

平台上不要做“默认所有设备都有你想要的传感器”。应该先做 capability graph，再做 fallback tree。

Android 端公开 API 最完整：`DisplayMetrics` 提供 `xdpi` / `ydpi`，而官方文档也明确说 density 这类 UI density 并不等于真实屏幕尺寸；环境光这边有 `TYPE_LIGHT` 这样的硬件环境传感器；对于双设备或研究模式，ARCore Depth API 可以给出以毫米计的 depth image，不过不是所有设备都支持，而且需要显式启用。

Web 端更适合研究原型和双设备实验，不适合作为“自动拿全量物理参数”的主平台。`getUserMedia()` 需要 secure context 和用户授权；`devicePixelRatio` 会受 page zoom 影响；`AmbientLightSensor` 目前仍是 experimental、非 Baseline，而且可能被 Permissions Policy 拦掉。也就是说，Web 端必须把“物理标定卡 + 手工回退 + 能力探测”当成常态，而不是异常。

单设备手机模式下，最现实的距离通道是前置 RGB 摄像头上的 iris-based 估计。MediaPipe Iris 官方文档写得很明确：它能用单 RGB camera 实时跟踪 iris / pupil / eye contour，并给 metric distance，官方给出的相对误差是小于 10%。但这只能当先验或在线监控，不能当绝对 metrology：因为 40 cm 距离上 10% 误差就意味着大约 4 cm 的距离误差，换成 vergence 误差约是 0.25 D。这对 refraction 已经不算小了，所以需要一段一次性个体距离校准。

不要把 autofocus metadata 当主观验光的核心量。Android 端只有在 focus distance calibration 为 calibrated 或 approximate 时，focus distance 才有可解释的 diopter 意义；uncalibrated 模式根本不对应物理单位。iOS 端 `AVCaptureDevice.lensPosition` 官方也明确说它不对应精确物理距离，设备间也不一致。Eurypha 里，相机的职责应当是距离、头位、遮挡、眨眼、质量控制，不是“直接从镜头位置读出近视”。

因此平台能力树应写成：

- `single_phone`：前置相机 + MediaPipe Iris + 手工屏幕标定
- `dual_device`：外部显示器出刺激，手机只做距离/质量控制；Android 研究模式可选 ARCore depth
- `manual_fallback`：没有可靠传感器时，允许用户输入距离和环境分级，但报告降权

## 5. 物理模型：运行时低维，离线全物理

这是这次重规划最关键的部分。

### 5.1 参数化不要从 sphere / cyl / axis 开始，而要从 power vector 开始

运行时主状态用 power vectors，而不是直接用 `S/C/A`。用 `M`、`J0`、`J45` 来表示低阶屈光误差，原因很简单：它们是更适合数值优化和统计分析的直角坐标表示，现代 refraction / vector-analysis 文献也一直沿这条线工作。

换算关系用 minus-cylinder 记法时可以直接写成：

```text
M = S + C / 2
J0 = -(C / 2) * cos(2A)
J45 = -(C / 2) * sin(2A)
```

反过来：

```text
C = -2 * sqrt(J0^2 + J45^2)
A = 0.5 * atan2(J45, J0) 映射到 [0, 180°)
S = M - C / 2
```

我会把这套表示作为唯一内部真值表示。Sphere / cylinder / axis 只是输出格式，不是内部状态。

再强调一条边界：Eurypha v1 不在线求 full Zernike wavefront。普通手机视觉任务能稳健识别的是低阶 refractive state，不是完整像差场。这个取舍是有光学理由的：正常年轻眼在 5 mm pupil 下，超过 99% 的 RMS wavefront error 集中在前四阶 Zernike 项里，而大约 91% 仅来自二阶项；同时，把 wavefront defocus 直接换成 diopters 在存在 spherical aberration 时并不干净，Tarrant 等人的工作就明确指出了高阶项会污染 defocus / accommodation 的解释。也就是说，高阶像差应先作为 simulator 里的 nuisance prior，被边缘化，而不是运行时主状态。

### 5.2 设备与显示模型

对显示器，模型必须从物理毫米和视角出发，而不是逻辑像素。

如果某个关键笔画宽度是 `nx` 个像素，像素节距是 `px` mm/px，那么物理宽度就是：

```text
wx = nx * px
```

观看距离 `d` 下，对应视角近似：

```text
ax ≈ 2 * arctan(wx / (2d))
```

小角度下可近似成：

```text
ax ≈ wx / d
```

Android 端可用 `xdpi` / `ydpi` 给出初始节距种子；Web 端由于 `devicePixelRatio` 会随 page zoom 改变，不能把 CSS px 或绝对 CSS 单位当真实物理尺寸，因此 Web 必须强制经过外部标定卡。Android 端也建议保留一次卡片验证，因为这能把整个 pipeline 统一起来。

我建议 `DisplayCalibration` 结构里至少有这些字段：

```rust
struct DisplayCalibration {
    pitch_x_mm: f64,
    pitch_y_mm: f64,
    active_width_px: u32,
    active_height_px: u32,
    zoom_factor: f64,
    orientation: ScreenOrientation,
    luminance_mode: LuminanceMode,
}
```

这里的 `luminance_mode` 在 v1 不是做精确 photometry，而是分级：`LockedHigh`、`LockedMedium`、`Unknown`。因为手机和浏览器通常不给你可靠的绝对屏幕亮度。

### 5.3 运行时低维光学模型

每只眼的运行时状态我建议设成：

```text
x = [M, J0, J45, a, p, β]
```

其中 `a` 是 accommodation bias，`p` 是 pupil diameter，`β` 是 intrinsic blur / neural blur floor。观测距离为 `d` 米，则目标 vergence demand 是 `1 / d` D。把 refraction 写成二阶 power matrix：

```text
F = [[M + J0, J45],
     [J45, M - J0]]
```

加上 viewing demand 与 accommodation 后，残余 power matrix 为：

```text
Fres = [[M + J0, J45],
        [J45, M - J0]] + (1 / d - a) I
```

任意方向 `ϕ` 的 meridional residual defocus 则是：

```text
ΔF(ϕ) = M + 1 / d - a + J0 * cos(2ϕ) + J45 * sin(2ϕ)
```

这一步很关键：far point、轴位、散光块、slit block 全都可以在这个统一公式下解释。

当只做低阶近似时，可以用 blur-circle 的解析近似作为 runtime fallback。已有文献给出球面 defocus 下 blur circle diameter 与 pupil size 和 defocus 成正比，并给出 `MAR ≈ B / 4` 这样的近似；同时 pupil 变小会增大 depth of focus，这是 pinhole effect 的核心。于是运行时可用：

```text
B(ϕ) ≈ p * |ΔF(ϕ)|
MAR(ϕ) ≈ max(MAR0, B(ϕ) / 4)
```

这里 `p` 用米，`B` 是弧度量级；`MAR0` 吸收 diffraction floor、neural blur 和显示有限采样。这个解析式不需要成为最终模型，但它非常适合 v1：便宜、稳定、可解释，而且能直接驱动初版 solver。

### 5.4 离线全物理模型

完整物理模型不该直接塞进手机 runtime，而应该放进 `eurypha-optics-wave` 模拟器。它的职责有两个：第一，生成 synthetic fixtures；第二，把低维 runtime 模型校准到更真实的光学行为。

这层模型用标准 wavefront-to-PSF 路线：

```text
W(x, y) = WLOA(x, y) + WHOA(x, y)
WHOA(x, y) = Σk ck Zk(x, y)
P(x, y) = A(x, y) * exp(i * 2π / λ * W(x, y))
PSF = |F{P}|^2
Iret = Istim * PSF
```

从 wavefront 算 PSF / retinal image 本身就是视觉光学的标准做法，而图像质量指标与视觉表现之间存在可预测关系，这给 simulator 到 psychometric surrogate 的蒸馏提供了依据。

这里我建议不要迷信一个通用单值指标。更合理的是按任务定义 task-specific metric：

- 对 Tumbling E / Landolt C：做 class template matching，看正确模板与最近错误模板的 margin
- 对 grating：看 orientation energy 或相关方向的 MTF
- 对 astigmatic dial：看扇区方向上的 sharpness anisotropy
- 对 slit block：直接看 principal meridian 上的 through-focus maximum

然后用 simulator 生成一个 surrogate：

```text
Q = fsurrogate(M, J0, J45, a, p, β, stimulus, d)
```

运行时只调用 surrogate，不直接跑 FFT。

### 5.5 pinhole 与 stenopeic slit 进入模型，而不是只进 UI

`pinhole` 和 `slit` 都不该只是 UI 提示词，它们要进 forward model。

`pinhole` 最简单，本质就是把有效 pupil 改小。StatPearls 对 pupil size 的总结很直接：瞳孔缩小会增加 depth of focus、增强 visual acuity，这就是 pinhole effect。

`stenopeic slit` 更有价值。临床描述里它能更准确地确定 astigmatic refractive error 的 orientation 和 power；典型 slit 小于 1 mm 宽、约 15 mm 长；旋转 slit 找到最清晰方向就是第一 principal meridian，再转 90° 找第二 principal meridian，两者差值给 cylinder，第一 principal meridian 就是 minus-cylinder axis。

在模型里，slit 可以直接写成一个旋转后的矩形 aperture：

```text
Aslit(x, y; α) = 1(|x'| <= ws / 2, |y'| <= ls / 2)
```

其中 `(x', y')` 是按角度 `α` 旋转后的坐标。它的物理意义不是“让图更黑”，而是在与 slit 垂直的方向上显著缩小有效 pupil，从而隔离 meridian。这条路是 cylinder / axis 做稳的关键。我甚至会把它定义成 v1.5 或 v2 的“高精度物理附件路径”。

## 6. 观测模型与试验电池

响应模型统一用 psychometric likelihood。对每个 trial `i`，设刺激为 `si`，求解器状态为 `x`，则：

```text
P(yi = 1 | x, si) = γi + (1 - γi - λ) * σ((Q(x, si) - τ) / σq)
```

其中 `γi` 是 guess rate，4AFC 时就是 `0.25`；`λ` 是 lapse rate。调度器直接用 QUEST+ 思路：下一题选使 expected information gain 最大的刺激。QUEST 是经典 Bayesian adaptive psychometric 方法，QUEST+ 则把它推广到多刺激维度和多 psychometric 参数。

测试电池我建议定成 4 个 block。

第一个 block 是 baseline acuity + reliability。用 4AFC Tumbling E 或 8AFC Landolt C，先估 `MAR0`、response noise 和用户是否理解任务。这里不估度数，只估这个用户有没有资格继续跑更细的 block。

第二个 block 是 far-point block。已有手机主观验光工作就是通过 far point 距离来估 refraction，而且已有研究使用 20/20 Tumbling E 作为任务。这里我们不让用户“看代码”，而是让用户在受控 optotype 上完成 just-resolved 任务，同时记录距离。

第三个 block 是 axis block。这里用方向性很强的 grating 或 astigmatic dial，在接近阈值的空间频率上扫方向，给 `J0`、`J45` 一个先验。

第四个 block 是 cylinder refinement。无附件路径就做 axis / axis+90° 两个 meridian 的联合阈值拟合；有 slit 附件路径则直接测两个 principal meridian 的 far point，然后按：

```text
S = max(F1, F2)
C = min(F1, F2) - max(F1, F2)
```

输出 minus-cylinder 格式，轴位取较不 minus 的 principal meridian 方向。

要注意，accommodation 仍然是 nuisance variable。已有研究里 NETRA 在 cycloplegia 下与主观 refraction 的关系会变化，这再次说明 accommodation 不能假装不存在。Eurypha 里，`a` 应是被显式建模并带先验的变量，而不是被偷偷吞进“噪声”。

## 7. 求解器设计：默认透明网格，不上来就 MCMC

开源项目第一版不应从 HMC / VI 开始。默认 solver 应该是一个透明的离散 posterior grid：

```text
p(x | y1:n) ∝ p(x) * Πi p(yi | x, si)
```

其中对 `M`、`J0`、`J45` 走主网格；对 `a`、`p`、`β` 用小型离散先验做边缘化。好处是：

- 行为完全可重放
- 后验多峰时你能看见
- 可信区间天然可算
- 便于做 fixture diff
- 便于和 simulator 校正

之后再加 `LaplaceSolver` 或 `ParticleSolver` 都行，但不该作为默认。对开源项目来说，透明性比炫技更值钱。

输出报告也不要只给一个点。至少要给：

- `estimate_map`
- `estimate_mean`
- `credible_interval_95`
- `posterior_entropy`
- `quality_flags`
- `sensor_uncertainty_summary`
- `model_version_hash`

## 8. 质量控制与不可判定规则

Eurypha 的专业感，很大一部分体现在它知道什么时候不该报数。

必须内置以下不可判定规则：

- 屏幕未完成物理标定
- 距离 probe 不稳定
- 单眼遮挡不可信
- posterior 明显多峰
- repeat block 前后差异过大
- pinhole 提升模式异常，或 pinhole 后仍明显差
- 任务理解失败、lapse rate 高
- 传感器能力太弱，只能手输太多关键量

`pinhole` 规则尤其重要。临床上 pinhole 改善通常提示问题主要来自 refractive error，而不是眼底或晶状体等其他病变；如果 pinhole 帮助很小，但 acuity 仍差，就不该把结果继续解释成“只是近视散光”。

## 9. 数据、协议与开源治理

我会把“开源项目”这件事做成科学软件，而不是普通 App 仓库。也就是：

- 原始视频默认本地处理，不上传
- 上传或共享的默认对象是去标识化 `TrialRecord` 和 `CalibrationRecord`
- 每次 release 都附 public benchmark corpus 的差分报告
- `design/adr/` 保存架构决策
- 模型升级走 RFC / ADR，而不是直接改主干
- protocol schema 版本化，报告可回放

推荐固定 4 类公开工件：

- `synthetic-fixtures`：由波动光学模拟器生成
- `human-trial-logs`：匿名化的真实 trial 数据
- `golden-reports`：核心病例的标准输出
- `benchmark-suite`：性能和数值回归集

这样别人 fork Eurypha 时，不只是拿到代码，还拿到验证装置。

## 10. 分阶段实施顺序

我会按这个顺序推进，而不是先写移动端 UI。

第一阶段：core + sim + `eurypha-cli`。

先把 workspace、units、protocol、analytic optics、grid solver、wavefront simulator、CLI 跑起来。这个阶段结束时，你应该已经可以输入一个 JSON trial log，稳定复现 posterior 和报告。

第二阶段：`eurypha-web-lab`。

做一个研究用 Web 客户端，支持 `getUserMedia`、标定卡、手动距离回退、双设备模式。这个阶段的目标不是“发布给普通用户”，而是加快任务设计和数据采集。

第三阶段：`android-mvp`。

把 Rust core 通过 `UniFFI` 暴露给 Kotlin，接入前置相机、MediaPipe Iris、环境光传感器、能力探测与回退树。Android 之所以排在 Web 后面，是因为求解器和协议应先被打磨，再去承受移动端复杂性。对应应用壳保持为 `apps/eurypha-android`。

第四阶段：`astig-v1`。

加入 axis block、grating / dial、slit accessory path，把 cylinder / axis 真正做稳。

第五阶段：validation。

先在健康成人、近视或规则散光人群上对 manifest refraction 做方法学比较；再决定是否扩人群。因为现有证据已经很清楚：健康眼和复杂角膜状态不是一个难度级别。

## 11. 我会如何定义第一个“真正可用”的开源版本

如果现在就冻结方案，我会把第一个可交付版本定义成：

- Rust core workspace 完整
- `eurypha-cli` 可从 trial log 输出 posterior
- `eurypha-web-lab` 可跑 baseline acuity + far-point block
- `eurypha-android` 可跑单眼、前置相机 iris distance、手工标定
- 输出只承诺 `SE + rough axis prior + QC`
- cylinder 数值只有在 slit path 跑通并稳定前才标为 experimental
