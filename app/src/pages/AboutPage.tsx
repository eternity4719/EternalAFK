import { openUrl } from "@tauri-apps/plugin-opener";
import { styled } from "@linaria/react";
import type { AppInfo } from "../ipc";
import iconUrl from "../../src-tauri/icons/128x128.png";
import { Button, Card, CardTitle } from "../components/ui";

const Hero = styled.div`
  display: flex;
  align-items: center;
  gap: 18px;

  img {
    width: 72px;
    height: 72px;
    image-rendering: pixelated;
  }

  h1 {
    margin: 0;
    font-size: 24px;
  }

  p {
    margin: 4px 0 0;
    color: var(--text-2);
  }
`;

const Text = styled.div`
  font-size: 13.5px;
  line-height: 1.8;
  color: var(--text-2);

  p {
    margin: 0 0 8px;
  }

  b {
    color: var(--text);
  }
`;

const Row = styled.div`
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
`;

export const SITE = "https://4.mcyyy.com";
export const REPO = "https://github.com/eternity4719/EternalAFK";

export function AboutPage({ info }: { info: AppInfo | undefined }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14, maxWidth: 820 }}>
      <Card>
        <Hero>
          <img src={iconUrl} alt="" />
          <div>
            <h1>永恒挂机</h1>
            <p>免费、开源的我的世界多账号挂机工具 · 版本 {info?.version}</p>
          </div>
        </Hero>
      </Card>
      <Card>
        <CardTitle>永恒世界服务器</CardTitle>
        <Text>
          <p>
            永恒挂机由<b>永恒世界服务器</b>开发,不挑服务器,在「设置」里填上地址就能挂别的服务器。默认地址填的是我们的服务器{" "}
            <b>1.mcyyy.com</b>,允许挂机刷怪和钓鱼,欢迎来玩。
          </p>
          <p>官网有服务器介绍、客户端下载、排行榜和一堆小工具。</p>
        </Text>
        <Row>
          <Button variant="primary" onClick={() => openUrl(SITE)}>
            打开官网 4.mcyyy.com
          </Button>
        </Row>
      </Card>
      <Card>
        <CardTitle>守规矩</CardTitle>
        <Text>
          <p>挂机只做原版客户端做得到的事,不会触发服务器的反作弊:</p>
          <p>
            · 每次出手只打一只怪,只打看得见、够得着的,不隔墙;<br />
            · 先转头再出手,出手会挥手;吃东西、用物品的时候不打;<br />
            · 钓鱼看浮漂的咬钩信号收竿。
          </p>
          <p>服务器装了省流压缩(NetSqueeze)的话会自动用上,挂机更省服务器带宽。</p>
        </Text>
      </Card>
      <Card>
        <CardTitle>开源</CardTitle>
        <Text>
          <p>
            源代码按 <b>GPL-3.0</b> 公开,任何人都能看、能改;拿去改了再发布,也必须公开源代码。基于开源的 Rust 机器人库 Azalea,物品图标来自
            minecraft-textures。
          </p>
        </Text>
        <Row>
          <Button onClick={() => openUrl(REPO)}>源代码</Button>
        </Row>
      </Card>
    </div>
  );
}
