# 从头重建：循环小网络（#2687 乙路线）

输入低分颜色、深度、运动、反应遮罩和上一帧自己的输出，预测两倍分辨率画面。不依赖任何现成超分算法。
样本格式、色调映射和打分脚本与修正路线共用（`../offline/neural/` 的 `gen.sh`、`score.py`），不改它们。

```sh
python3 -B net.py                                      # 参数量与每输入像素乘加
python3 -B train.py TRAIN_DIR OUT.pt --steps 20000     # 可加 --init 预训练权重
python3 -B predict.py EVAL_DIR OUT.pt PRED_DIR
python3 -B ../offline/neural/score.py EVAL_DIR --pred scratch=PRED_DIR --out report.json
```

权重和样本不进仓库。需要 PyTorch 与 NumPy，游戏和服务端不依赖它们。
