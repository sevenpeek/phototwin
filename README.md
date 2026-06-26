# PhotoTwin

PhotoTwin 是一个用 Rust 写的本地相似图片检测工具。它解决的问题是：
同一张图片如果被缩放、重新压缩、改成另一种格式，普通文件哈希会认为它们完全不同；
但从人的角度看，它们其实还是同一张或很相似的图片。

本项目希望完成一个从扫描、识别、分组、报告到安全整理的完整流程。

## 主要功能

- 递归扫描目录中的 JPG、PNG、WebP 图片。
- 为每张图片提取 64 位 dHash、RGB 颜色直方图和宽高比。
- 根据汉明距离和综合得分判断图片是否相似。
- 使用 BK-tree 减少需要比较的图片对数量。
- 使用并查集把相互关联的相似图片合并成一组。
- 生成带缩略图的 HTML 报告，并推荐每组中分辨率较高的图片。
- 支持预览隔离、执行隔离和根据 manifest 恢复文件。
- 提供数据集生成、阈值评估和性能测试命令，方便写实验报告。

## 编译

```powershell
cargo build --release
```

## 常用命令

扫描图片目录并生成报告：

```powershell
cargo run --release -- scan ./photos --report result.html
```

比较两张图片：

```powershell
cargo run --release -- compare first.jpg second.jpg
```

预览第 1 组相似图片的隔离方案：

```powershell
cargo run --release -- quarantine ./photos --group 1
```

确认后真正移动文件：

```powershell
cargo run --release -- quarantine ./photos --group 1 --apply
```

根据程序输出的 manifest 恢复文件：

```powershell
cargo run --release -- restore ./photos/.phototwin-quarantine/manifest-123.json
```

生成实验数据集：

```powershell
cargo run --release -- prepare-dataset ./source-images ./dataset --limit 20
```

评估不同阈值的准确率：

```powershell
cargo run --release -- evaluate ./dataset --output evaluation.csv
```

比较暴力搜索和 BK-tree 搜索的性能：

```powershell
cargo run --release -- benchmark ./dataset --iterations 30 --output benchmark.csv
```

## 相似度计算方式

程序会把三部分特征合成最终得分：

```text
70% dHash 结构相似度 + 20% 颜色直方图相似度 + 10% 宽高比相似度
```

一对图片必须同时满足下面两个条件，才会被认为相似：

```text
汉明距离 <= max-distance
综合得分 >= min-score
```

默认阈值比较保守。不同图片集的效果会有差异，所以项目里另外做了
`evaluate` 命令来测试不同阈值。

## 代码结构

```text
src/
  main.rs         程序入口，负责调用各个命令
  cli.rs          命令行参数定义
  model.rs        图片记录、相似度结果等基础结构
  scanner.rs      扫描目录，读取缓存，并行提取新图片特征
  fingerprint.rs  提取 dHash 和颜色直方图
  similarity.rs   计算两张图片的相似度
  bktree.rs       BK-tree 候选搜索
  cluster.rs      并查集分组
  cache.rs        JSON 特征缓存
  report.rs       生成 HTML 报告
  quarantine.rs   隔离和恢复图片
  dataset.rs      生成实验数据集
  evaluate.rs     阈值实验
  benchmark.rs    性能实验
  error.rs        统一错误类型
```

## 工程检查

提交前可以运行：

```powershell
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

## 当前局限

目前的 dHash 对缩放、压缩、亮度变化比较稳定，但对 90 度旋转不敏感。
后续可以加入旋转后的多方向指纹，或者改用 DCT/pHash 来提升鲁棒性。
