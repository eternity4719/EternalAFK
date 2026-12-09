# 永恒挂机网页版(Docker 版)的镜像。
# 程序在 GitHub Actions 上按架构分别编好(server/,界面编在程序里),这里只把它装进去:
# docker/amd64/eternal-afk-server、docker/arm64/eternal-afk-server。见 .github/workflows/release.yml
#
# 用法:docker run -d --restart unless-stopped -p 8080:8080 -v ./data:/data -e AFK_PASSWORD=你的密码 ghcr.io/eternity4719/eternal-afk
FROM ubuntu:24.04

LABEL org.opencontainers.image.source="https://github.com/eternity4719/EternalAFK"
LABEL org.opencontainers.image.description="永恒挂机网页版:免费开源的我的世界多账号挂机工具,浏览器里操作"
LABEL org.opencontainers.image.licenses="GPL-3.0-or-later"

# 正版登录要连微软的 HTTPS 接口
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*

ARG TARGETARCH
COPY --chmod=755 docker/${TARGETARCH}/eternal-afk-server /usr/local/bin/eternal-afk-server

ENV AFK_DATA=/data AFK_PORT=8080
VOLUME /data
EXPOSE 8080
# docker stop 发 SIGTERM,程序收到后让号下线、统计落盘再退出
STOPSIGNAL SIGTERM
ENTRYPOINT ["eternal-afk-server"]
