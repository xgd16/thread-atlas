# Thread Atlas

Thread Atlas 把 Python 里的 LangGraph 构图代码变成项目级、可交互、可导航的实时工作流工作台。

它会识别 `StateGraph`、`MessageGraph` 和 `Graph`，沿导入和构建函数解析项目文件，展开已编译子图，并展示节点、直接边、条件分支、回环、入口、终点以及状态 Schema。

你可以固定正在查看的工作流再跳转源码，按需浏览项目工作流目录，探索最短路线与回环，并区分已解析、推断和动态结构。还能与内存快照或历史分析 JSON 比较，并在不执行 Python、不联网的前提下叠加本地 JSON/JSONL 运行轨迹。

全部逻辑都在插件沙箱内本地运行，不申请网络、剪贴板、进程或写入权限。

开发者：[xgd16](https://github.com/xgd16)
