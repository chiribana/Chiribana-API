# WebUI

Chiribana API 自带一个 KernelSU WebUI，用于展示 API 模块和通用模块信息。

## 文件

```text
webroot/index.html
webroot/config.json
```

安装后路径：

```text
/data/adb/modules/chiribana_api/webroot/
```

WebUI 不依赖外部字体、外部 CSS 或外部 JavaScript。

## 页面

### 模块页

主页标题为：

```text
Chiribana API
```

内容：

```text
已安装 N 个模块 · M 个支持 Chiribana API 的模块
支持 Chiribana API 的模块
模块卡片
```

模块卡片包含：

```text
模块名
API v1 徽标
已启用 / 已停用
已加载 / 未加载
版本 · 作者
描述
```


已安装数量使用 KernelSU 的模块目录数量：

```text
/data/adb/modules
```

支持数量来自当前 `modules.list` 中有效且带 API 的模块。

### 模块详情

点击模块卡片进入二级详情：

```text
返回
已启用
已加载 / 未加载
模块名称
版本 · 作者
描述
版本 / 作者 / 模块 ID

Chiribana API
  接入状态
  模块 API 版本
  能力

模块状态

更多信息
  版本代码
  模块目录
  分组
  依赖能力
  可选能力
  可选依赖
  错误
  警告

提供的接口
  接口名
  方法列表
  优先级
```

“更多信息”里的能力不会重复显示 API 卡片中的“能力”。接口信息来自模块 manifest 的 `provides`。

### 关于页

包含：

```text
模块 ID
已安装模块
支持 Chiribana API 的模块
模块目录
作者
更新链接
```

点击“更新链接”打开：

```text
https://pan.quark.cn/s/679d60a011ed
```

## 主题

WebUI 跟随系统外观：

```text
prefers-color-scheme: dark
prefers-color-scheme: light
```

深色模式使用深色风格；浅色模式使用相同布局的浅色版本。WebUI 内不提供应用级主题开关。

## 调用方式

WebUI 使用 `window.ksu.exec` 调用：

```text
/data/adb/modules/chiribana_api/bin/chiribana-api
```

主要依赖：

```text
system.info
modules.list
modules.get
status.get
```

WebUI 也兼容模块级 `modules.api <module> info/status/actions` 调用，将其映射到当前 API 的：

```text
modules.get
status.get
空 actions
```

## 边界

WebUI 只做公共展示：

- 不渲染 HMA、TEE、存储隐藏等模块业务页面
- 不写模块业务配置
- 不代替模块自己的客户端
