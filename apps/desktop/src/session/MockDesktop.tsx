import { useEffect, useRef } from 'react';

function roundRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.arcTo(x + w, y, x + w, y + h, rr);
  ctx.arcTo(x + w, y + h, x, y + h, rr);
  ctx.arcTo(x, y + h, x, y, rr);
  ctx.arcTo(x, y, x + w, y, rr);
  ctx.closePath();
}

function drawCursor(ctx: CanvasRenderingContext2D, x: number, y: number) {
  ctx.save();
  ctx.translate(x, y);
  ctx.shadowColor = 'rgba(0,0,0,0.45)';
  ctx.shadowBlur = 10;
  ctx.shadowOffsetY = 3;
  ctx.beginPath();
  ctx.moveTo(0, 0);
  ctx.lineTo(0, 25);
  ctx.lineTo(6.5, 18.5);
  ctx.lineTo(11, 28);
  ctx.lineTo(15.5, 26);
  ctx.lineTo(11, 16.5);
  ctx.lineTo(20, 16.5);
  ctx.closePath();
  ctx.fillStyle = '#ffffff';
  ctx.fill();
  ctx.shadowColor = 'transparent';
  ctx.lineWidth = 1.6;
  ctx.strokeStyle = 'rgba(0,0,0,0.65)';
  ctx.lineJoin = 'round';
  ctx.stroke();
  ctx.restore();
}

function trafficLights(ctx: CanvasRenderingContext2D, x: number, y: number, r = 7) {
  const colors = ['#ff5f57', '#febc2e', '#28c840'];
  colors.forEach((c, i) => {
    ctx.beginPath();
    ctx.arc(x + i * (r * 2.6), y, r, 0, Math.PI * 2);
    ctx.fillStyle = c;
    ctx.fill();
  });
}

export function MockDesktop({
  pointer,
  peerName,
  platform,
  canvasRef,
}: {
  pointer?: { x: number; y: number };
  peerName: string;
  platform: string;
  canvasRef?: React.RefObject<HTMLCanvasElement | null>;
}) {
  const innerRef = useRef<HTMLCanvasElement>(null);
  const ref = canvasRef ?? innerRef;
  const pointerRef = useRef(pointer);
  pointerRef.current = pointer;

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    canvas.width = 1920;
    canvas.height = 1080;
    let raf = 0;
    let last = 0;

    const draw = (t: number) => {
      raf = requestAnimationFrame(draw);
      if (t - last < 33) return;
      last = t;
      const time = new Date();

      // ---- wallpaper
      ctx.fillStyle = '#15161b';
      ctx.fillRect(0, 0, 1920, 1080);
      let g = ctx.createRadialGradient(1480, 140, 40, 1480, 140, 900);
      g.addColorStop(0, 'rgba(238,126,78,0.34)');
      g.addColorStop(0.5, 'rgba(160,72,60,0.12)');
      g.addColorStop(1, 'rgba(21,22,27,0)');
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, 1920, 1080);
      g = ctx.createRadialGradient(260, 940, 60, 260, 940, 1000);
      g.addColorStop(0, 'rgba(70,96,168,0.22)');
      g.addColorStop(1, 'rgba(21,22,27,0)');
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, 1920, 1080);
      g = ctx.createRadialGradient(1050, 620, 80, 1050, 620, 760);
      g.addColorStop(0, 'rgba(120,86,152,0.14)');
      g.addColorStop(1, 'rgba(21,22,27,0)');
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, 1920, 1080);

      // faint mesh dots
      ctx.fillStyle = 'rgba(255,255,255,0.055)';
      for (let y = 70; y < 1080; y += 56) {
        for (let x = 70; x < 1920; x += 56) {
          ctx.beginPath();
          ctx.arc(x, y, 1.4, 0, Math.PI * 2);
          ctx.fill();
        }
      }

      // ---- menu bar
      ctx.fillStyle = 'rgba(14,15,18,0.55)';
      ctx.fillRect(0, 0, 1920, 43);
      ctx.fillStyle = 'rgba(255,255,255,0.88)';
      ctx.font = '600 17px "Inter Variable", "Microsoft YaHei UI", sans-serif';
      ctx.textBaseline = 'middle';
      ctx.beginPath();
      ctx.arc(30, 21.5, 7, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(255,255,255,0.92)';
      ctx.fill();
      const menus = ['访达', '文件', '编辑', '显示', '前往', '窗口'];
      let mx = 50;
      menus.forEach((m, i) => {
        ctx.fillStyle = i === 0 ? 'rgba(255,255,255,0.95)' : 'rgba(255,255,255,0.66)';
        ctx.fillText(m, mx, 22);
        mx += ctx.measureText(m).width + 26;
      });
      const clock = time.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' });
      ctx.textAlign = 'right';
      ctx.fillStyle = 'rgba(255,255,255,0.82)';
      ctx.font = '500 16px "Inter Variable", "Microsoft YaHei UI", sans-serif';
      ctx.fillText(`${time.toLocaleDateString('zh-CN', { month: 'long', day: 'numeric' })}  ${clock}`, 1888, 22);
      ctx.textAlign = 'left';

      // ---- notes window
      const wx = 236;
      const wy = 132;
      const ww = 1190;
      const wh = 762;
      ctx.save();
      ctx.shadowColor = 'rgba(0,0,0,0.5)';
      ctx.shadowBlur = 70;
      ctx.shadowOffsetY = 26;
      roundRect(ctx, wx, wy, ww, wh, 20);
      ctx.fillStyle = '#FAF9F5';
      ctx.fill();
      ctx.restore();

      // title bar
      ctx.save();
      roundRect(ctx, wx, wy, ww, wh, 20);
      ctx.clip();
      ctx.fillStyle = '#F1EFE7';
      ctx.fillRect(wx, wy, ww, 50);
      ctx.strokeStyle = 'rgba(31,30,29,0.08)';
      ctx.beginPath();
      ctx.moveTo(wx, wy + 50);
      ctx.lineTo(wx + ww, wy + 50);
      ctx.stroke();
      trafficLights(ctx, wx + 26, wy + 25, 7);
      ctx.fillStyle = 'rgba(31,30,29,0.5)';
      ctx.font = '500 15px "Inter Variable", "Microsoft YaHei UI", sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText('工作笔记 — 冬季计划', wx + ww / 2, wy + 26);
      ctx.textAlign = 'left';
      ctx.restore();

      // sidebar
      ctx.fillStyle = '#F6F4ED';
      ctx.fillRect(wx, wy + 50, 236, wh - 50);
      ctx.strokeStyle = 'rgba(31,30,29,0.07)';
      ctx.beginPath();
      ctx.moveTo(wx + 236, wy + 50);
      ctx.lineTo(wx + 236, wy + wh);
      ctx.stroke();

      ctx.fillStyle = 'rgba(31,30,29,0.38)';
      ctx.font = '600 11px "Inter Variable", sans-serif';
      ctx.fillText('工 作 区', wx + 26, wy + 92);

      const items = ['收件箱', '项目笔记', '设计评审', '阅读清单', '归档'];
      items.forEach((item, i) => {
        const iy = wy + 128 + i * 46;
        if (i === 1) {
          roundRect(ctx, wx + 14, iy - 16, 208, 36, 8);
          ctx.fillStyle = '#F4E4DA';
          ctx.fill();
        }
        ctx.beginPath();
        ctx.arc(wx + 34, iy, 4, 0, Math.PI * 2);
        ctx.fillStyle = i === 1 ? '#C2603C' : 'rgba(31,30,29,0.22)';
        ctx.fill();
        ctx.fillStyle = i === 1 ? '#93462A' : 'rgba(31,30,29,0.62)';
        ctx.font = `${i === 1 ? '600' : '500'} 16px "Inter Variable", "Microsoft YaHei UI", sans-serif`;
        ctx.fillText(item, wx + 50, iy + 1);
      });

      // main doc
      const dx = wx + 236 + 76;
      let dy = wy + 128;
      ctx.fillStyle = '#C2603C';
      ctx.font = '600 12px "Inter Variable", sans-serif';
      ctx.fillText('2 0 2 6   ·   冬 季 计 划', dx, dy);
      dy += 64;
      ctx.fillStyle = '#1F1E1D';
      ctx.font = '500 52px "Newsreader Variable", Georgia, serif';
      ctx.fillText('远程办公，', dx, dy);
      dy += 62;
      ctx.fillText('也可以很安静。', dx, dy);
      dy += 52;
      ctx.fillStyle = 'rgba(31,30,29,0.6)';
      ctx.font = '400 18px "Newsreader Variable", "Microsoft YaHei UI", serif';
      const lines = [
        '把设备连接做成一件不用思考的事：输入设备码，',
        '剩下的交给并行探测与自动选路。',
      ];
      lines.forEach((line) => {
        ctx.fillText(line, dx, dy);
        dy += 32;
      });
      dy += 22;

      const checks = [
        { text: '直连、局域网与 IPv6 自动优选', done: true },
        { text: '首次连接比对 6 位安全码', done: true },
        { text: 'EasyTier / N2N / FRP 作为备用路径', done: false },
        { text: '断线 3 秒内自动恢复', done: false },
      ];
      checks.forEach((c) => {
        roundRect(ctx, dx, dy - 12, 20, 20, 5);
        if (c.done) {
          ctx.fillStyle = '#C2603C';
          ctx.fill();
          ctx.strokeStyle = '#fff';
          ctx.lineWidth = 2.2;
          ctx.lineCap = 'round';
          ctx.beginPath();
          ctx.moveTo(dx + 5, dy - 2);
          ctx.lineTo(dx + 9, dy + 3);
          ctx.lineTo(dx + 15, dy - 5);
          ctx.stroke();
        } else {
          ctx.strokeStyle = 'rgba(31,30,29,0.25)';
          ctx.lineWidth = 1.6;
          ctx.stroke();
        }
        ctx.fillStyle = c.done ? 'rgba(31,30,29,0.55)' : 'rgba(31,30,29,0.8)';
        ctx.font = '400 17px "Inter Variable", "Microsoft YaHei UI", sans-serif';
        ctx.fillText(c.text, dx + 34, dy - 1);
        dy += 42;
      });

      // progress card
      const cx = dx + 470;
      const cy = wy + 128 + 330;
      roundRect(ctx, cx, cy, 330, 186, 14);
      ctx.fillStyle = '#F0EEE7';
      ctx.fill();
      ctx.strokeStyle = 'rgba(31,30,29,0.07)';
      ctx.stroke();
      ctx.fillStyle = 'rgba(31,30,29,0.5)';
      ctx.font = '600 11px "Inter Variable", sans-serif';
      ctx.fillText('本 周 进 度', cx + 24, cy + 30);
      ctx.fillStyle = '#1F1E1D';
      ctx.font = '500 40px "Newsreader Variable", Georgia, serif';
      ctx.fillText('68%', cx + 24, cy + 82);
      roundRect(ctx, cx + 24, cy + 108, 282, 8, 4);
      ctx.fillStyle = 'rgba(31,30,29,0.09)';
      ctx.fill();
      roundRect(ctx, cx + 24, cy + 108, 192, 8, 4);
      ctx.fillStyle = '#C2603C';
      ctx.fill();
      ctx.fillStyle = 'rgba(31,30,29,0.45)';
      ctx.font = '400 13px "Inter Variable", "Microsoft YaHei UI", sans-serif';
      ctx.fillText('12 项任务中已完成 8 项', cx + 24, cy + 144);

      // subtle page edge
      ctx.strokeStyle = 'rgba(31,30,29,0.06)';
      ctx.lineWidth = 1;
      roundRect(ctx, wx, wy, ww, wh, 20);
      ctx.stroke();

      // ---- terminal window
      const tx = 1244;
      const ty = 636;
      const tw = 560;
      const th = 300;
      ctx.save();
      ctx.shadowColor = 'rgba(0,0,0,0.55)';
      ctx.shadowBlur = 50;
      ctx.shadowOffsetY = 20;
      roundRect(ctx, tx, ty, tw, th, 14);
      ctx.fillStyle = '#1C1B19';
      ctx.fill();
      ctx.restore();
      roundRect(ctx, tx, ty, tw, th, 14);
      ctx.strokeStyle = 'rgba(255,255,255,0.09)';
      ctx.lineWidth = 1;
      ctx.stroke();
      trafficLights(ctx, tx + 22, ty + 20, 5.5);
      ctx.fillStyle = 'rgba(255,255,255,0.42)';
      ctx.font = '500 12px "Inter Variable", sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText('meshdesk — zsh', tx + tw / 2, ty + 21);
      ctx.textAlign = 'left';
      ctx.font = '400 15px "JetBrains Mono Variable", Consolas, monospace';
      const rows: Array<[string, string]> = [
        ['$ ', 'meshdesk host --port 21118'],
        ['  ', 'listening on 0.0.0.0:21118'],
        ['  ', 'lan discovery ready · code K7QM4X'],
        ['$ ', 'meshdesk connect --peer MacBook'],
        ['  ', 'lan 192.168.1.24 · 9ms · encrypted'],
      ];
      let ty2 = ty + 62;
      rows.forEach(([p, text], i) => {
        ctx.fillStyle = i === 3 ? 'rgba(217,119,87,0.95)' : 'rgba(217,119,87,0.75)';
        ctx.fillText(p, tx + 26, ty2);
        ctx.fillStyle = i === 4 ? 'rgba(111,187,149,0.9)' : 'rgba(242,239,231,0.78)';
        ctx.fillText(text, tx + 26 + ctx.measureText(p).width, ty2);
        ty2 += 34;
      });
      ctx.fillStyle = 'rgba(217,119,87,0.9)';
      ctx.fillText('$ ', tx + 26, ty2);
      if (Math.floor(t / 530) % 2 === 0) {
        ctx.fillStyle = 'rgba(242,239,231,0.8)';
        ctx.fillRect(tx + 48, ty2 - 11, 9, 16);
      }

      // ---- dock
      const dockW = 406;
      const dockX = (1920 - dockW) / 2;
      const dockY = 1002;
      roundRect(ctx, dockX, dockY, dockW, 62, 18);
      ctx.fillStyle = 'rgba(255,255,255,0.14)';
      ctx.fill();
      ctx.strokeStyle = 'rgba(255,255,255,0.12)';
      ctx.stroke();
      const appColors = ['#6f8ef2', '#d97757', '#6fbb95', '#c9a45c', '#a78bd0', '#7f9aa8'];
      appColors.forEach((c, i) => {
        const ax = dockX + 22 + i * 63;
        roundRect(ctx, ax, dockY + 10, 42, 42, 10);
        ctx.fillStyle = c;
        ctx.fill();
        ctx.fillStyle = 'rgba(255,255,255,0.32)';
        ctx.beginPath();
        ctx.arc(ax + 21, dockY + 31, 9, 0, Math.PI * 2);
        ctx.fill();
      });

      // ---- remote cursor
      const p = pointerRef.current;
      const idleX = 1010 + Math.sin(t / 2400) * 8;
      const idleY = 604 + Math.cos(t / 3100) * 6;
      drawCursor(ctx, p?.x ?? idleX, p?.y ?? idleY);

      // vignette
      g = ctx.createRadialGradient(960, 540, 420, 960, 540, 1080);
      g.addColorStop(0, 'rgba(0,0,0,0)');
      g.addColorStop(1, 'rgba(0,0,0,0.28)');
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, 1920, 1080);
    };

    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, []);

  return (
    <canvas
      ref={ref}
      className="max-h-full max-w-full rounded-[6px] shadow-[0_40px_120px_-30px_rgba(0,0,0,0.9)] ring-1 ring-white/10"
      style={{ aspectRatio: '1920 / 1080' }}
      aria-label={`${peerName} 的演示桌面（${platform}）`}
    />
  );
}
