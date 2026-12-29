# Thread Atlas

Thread Atlas 把 Python 里的 LangGraph 构图代码变成一张可交互、可导航的实时流程线路图。

它会识别 `StateGraph`、`MessageGraph` 和 `Graph`，沿导入关系解析附近项目文件，并展示节点、直接边、条件分支、回环、入口、终点以及状态 Schema。

它不止是一张静态图：每个状态字段都有**状态透镜**，可以查看哪些节点函数读取或写入它；还可以在不执行 Python 的情况下**演练一条从 Start 到 End 的路线**，并检查不可达节点、死路、缺少入口、未知目标和未使用字段等结构问题。

全部逻辑都在插件沙箱内本地运行，不申请网络、剪贴板、进程或写入权限。

开发者：[xgd16](https://github.com/xgd16)
