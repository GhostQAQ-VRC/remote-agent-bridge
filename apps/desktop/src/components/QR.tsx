import { useEffect, useState } from 'react';
import QRCode from 'qrcode';
import { cn } from './ui/primitives';

export function QR({
  value,
  size = 96,
  className,
}: {
  value: string;
  size?: number;
  className?: string;
}) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    void QRCode.toDataURL(value, {
      margin: 0,
      width: Math.max(256, size * 3),
      color: { dark: '#1f1e1d', light: '#ffffff' },
      errorCorrectionLevel: 'M',
    }).then((u) => {
      if (alive) setUrl(u);
    });
    return () => {
      alive = false;
    };
  }, [value, size]);

  return (
    <div
      className={cn(
        'inline-flex overflow-hidden rounded-[8px] border border-line bg-white p-1.5',
        className,
      )}
    >
      {url ? (
        <img
          src={url}
          width={size}
          height={size}
          alt="设备二维码"
          className="block rounded-[4px]"
        />
      ) : (
        <div
          className="block animate-pulse rounded-[4px] bg-[#eee]"
          style={{ width: size, height: size }}
        />
      )}
    </div>
  );
}
