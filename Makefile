# danmo-ui 开发快捷命令
# 用法：make help 查看全部目标

PORT ?= 8080

.DEFAULT_GOAL := help

.PHONY: help demo web web-build web-check \
        fmt fmt-check lint test preview

help: ## 显示可用目标
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

demo: ## 运行原生演示
	cargo run -p native-demo

web: ## 启动浏览器演示并自动打开浏览器（trunk serve，PORT 可覆盖端口）
	cd examples/web-demo && trunk serve --port $(PORT) --open

web-build: ## 构建浏览器演示（release，输出到 examples/web-demo/dist）
	cd examples/web-demo && trunk build --release

web-check: ## WebAssembly 编译检查
	cargo check -p web-demo --target wasm32-unknown-unknown

fmt: ## 格式化全部代码
	cargo fmt --all

fmt-check: ## 检查格式（不修改）
	cargo fmt --all --check

lint: ## Clippy 检查（警告即失败）
	cargo clippy --workspace --all-targets -- -D warnings

test: ## 运行全部测试
	cargo test --workspace

preview: ## 生成视觉预览 PNG（需要 wgpu/GPU，输出在 target/）
	cargo test -p native-demo --test preview -- --ignored --nocapture
	cargo test -p native-demo --test gallery_preview -- --ignored --nocapture
	cargo test -p native-demo --test gallery_preview_extra -- --ignored --nocapture
	cargo test -p native-demo --test workbench_preview -- --ignored --nocapture
	cargo test -p native-demo --test workbench_preview_extra -- --ignored --nocapture
