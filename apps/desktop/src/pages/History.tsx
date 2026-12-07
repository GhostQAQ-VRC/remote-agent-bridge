import { useMemo, useState } from 'react';
import {
  ArrowUpRight,
  CheckCircle2,
  Clock,
  History as HistoryIcon,
  RefreshCw,
  XCircle,
} from 'lucide-react';
import { useApp } from '../store/app';
import { bridge } from '../lib/bridge';
import {
  formatClock,
  formatDateLabel,
  formatDuration,
  formatTimer,
  routeModeNote,
  routeShowsAddress,
} from '../lib/format';
import type { RecentEntry } from '../lib/types';
import {
  Button,
  EmptyState,
  PlatformIcon,
  RouteBadge,
  Segmented,
  cn,
} from '../components/ui/primitives';
import { PageHeader } from '../components/PageHeader';

type Filter = 'all' | 'ok' | 'failed';

function StatusPill({ status }: { status: RecentEntry['status'] }) {
  if (status === 'ok') {
    return (
      <span className="inline-flex items-center gap-1 text-[10.5px] font-medium text-ok">
        <CheckCircle2 size={11.5} />
        已完成
      </span>
    );
  }
  if (status === 'failed') {
    return (
      <span className="inline-flex items-center gap-1 text-[10.5px] font-medium text-bad">
        <XCircle size={11.5} />
        连接失败
      </span>
    );
  }
  return <span className="text-[10.5px] font-medium text-ink-3">已取消</span>;
}

export function History() {
  const snapshot = useApp((s) => s.snapshot)!;
  const [filter, setFilter] = useState<Filter>('all');
  const { history } = snapshot;

  const filtered = useMemo(() => {
    if (filter === 'all') return history;
    if (filter === 'ok') return history.filter((h) => h.status === 'ok');
    return history.filter((h) => h.status !== 'ok');
  }, [history, filter]);

  const groups = useMemo(() => {
    const map = new Map<string, RecentEntry[]>();
    for (const entry of filtered) {
      const key = formatDateLabel(entry.at);
      map.set(key, [...(map.get(key) ?? []), entry]);
    }
    return [...map.entries()];
  }, [filtered]);

  const stats = useMemo(() => {
    const ok = history.filter((h) => h.status === 'ok');
    const totalMs = ok.reduce((acc, h) => acc + h.durationMs, 0);
    const successRate = history.length ? Math.round((ok.length / history.length) * 100) : 100;
    return { sessions: ok.length, totalMs, successRate };
  }, [history]);

  return (
    <div className="mx-auto w-full max-w-[1040px] px-9 pb-16 pt-7">
      <PageHeader
        eyebrow={
          <>
            <span>记录</span>
            <span className="h-[3px] w-[3px] rounded-full bg-ink-4" />
            <span>仅保存在本机</span>
          </>
        }
        title="连接记录"
        description="每一次会话的路径与耗时。记录不含画面、密码或任何密钥。"
        actions={
          <Segmented
            value={filter}
            onChange={setFilter}
            options={[
              { value: 'all', label: '全部' },
              { value: 'ok', label: '成功' },
              { value: 'failed', label: '异常' },
            ]}
          />
        }
      />

      <div className="mt-6 grid grid-cols-3 gap-3">
        {[
          { label: '成功会话', value: stats.sessions, suffix: '次', icon: <CheckCircle2 size={14} /> },
          {
            label: '连接总时长',
            value: stats.totalMs > 0 ? formatTimer(stats.totalMs) : '0:00',
            suffix: '',
            icon: <Clock size={14} />,
          },
          {
            label: '成功率',
            value: `${stats.successRate}`,
            suffix: '%',
            icon: <ArrowUpRight size={14} />,
          },
        ].map((s) => (
          <div key={s.label} className="card px-4 py-3.5">
            <div className="flex items-center gap-1.5 text-[10.5px] text-ink-3">
              <span className="text-ink-4">{s.icon}</span>
              {s.label}
            </div>
            <div className="mt-1.5 font-serif text-[26px] font-medium leading-none tracking-[-0.01em] text-ink">
              {s.value}
              <span className="ml-0.5 font-sans text-[12px] font-normal text-ink-3">{s.suffix}</span>
            </div>
          </div>
        ))}
      </div>

      <div className="mt-7 space-y-6">
        {groups.map(([label, entries]) => (
          <div key={label}>
            <div className="mb-2 flex items-center gap-2">
              <span className="eyebrow">{label}</span>
              <span className="text-[10px] text-ink-4">{entries.length} 次</span>
              <div className="h-px flex-1 bg-line/60" />
            </div>
            <div className="card overflow-hidden">
              {entries.map((entry, i) => (
                <div
                  key={entry.id}
                  className={cn(
                    'group flex items-center gap-3 px-4 py-3 transition-colors hover:bg-inset/40',
                    i > 0 && 'border-t border-line/70',
                  )}
                >
                  <div className="w-[42px] shrink-0 font-mono text-[10.5px] tabular text-ink-4">
                    {formatClock(entry.at)}
                  </div>
                  <PlatformIcon platform={entry.platform} size="sm" />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[12.5px] font-medium text-ink">{entry.name}</div>
                    <div className="mt-0.5 truncate font-mono text-[9.5px] text-ink-4">
                      {entry.code ??
                        (routeShowsAddress(entry.route)
                          ? entry.addr ?? '—'
                          : routeModeNote(entry.route))}
                    </div>
                  </div>
                  <RouteBadge kind={entry.route} className="hidden sm:inline-flex" />
                  <div className="hidden w-[74px] shrink-0 text-right text-[10.5px] text-ink-3 md:block">
                    {entry.status === 'ok' ? formatDuration(entry.durationMs) : '—'}
                  </div>
                  <div className="hidden w-[86px] shrink-0 text-right font-mono text-[10px] text-ink-4 lg:block">
                    {entry.width ? `${entry.width}×${entry.height}` : '—'}
                  </div>
                  <div className="w-[72px] shrink-0 flex justify-end">
                    <StatusPill status={entry.status} />
                  </div>
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    className="opacity-0 transition-opacity group-hover:opacity-100"
                    title="再次连接"
                    onClick={() => {
                      if (entry.code) void bridge.connect(entry.code, { method: 'auto' });
                      else if (entry.addr) void bridge.connect(entry.addr, { method: 'direct' });
                    }}
                  >
                    <RefreshCw size={13} />
                  </Button>
                </div>
              ))}
            </div>
          </div>
        ))}
      </div>

      {filtered.length === 0 && (
        <div className="card mt-6">
          <EmptyState
            icon={<HistoryIcon size={18} />}
            title={filter === 'all' ? '还没有连接记录' : '没有符合条件的记录'}
            description="完成一次远程会话后，这里会记录路径、时长与分辨率。"
            action={
              filter !== 'all' ? (
                <Button size="sm" variant="secondary" onClick={() => setFilter('all')}>
                  查看全部
                </Button>
              ) : undefined
            }
          />
        </div>
      )}
    </div>
  );
}
