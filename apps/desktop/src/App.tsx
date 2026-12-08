import { useEffect, useRef, useState } from 'react';
import { AlertTriangle, RotateCw } from 'lucide-react';
import { useApp } from './store/app';
import { Button } from './components/ui/primitives';
import { BootScreen, Toaster } from './components/ui/overlays';
import { TitleBar } from './components/TitleBar';
import { Sidebar } from './components/Sidebar';
import { Home } from './pages/Home';
import { Devices } from './pages/Devices';
import { History } from './pages/History';
import { Settings } from './pages/Settings';
import { AI } from './pages/AI';
import { Ssh } from './pages/Ssh';
import { Onboarding } from './pages/Onboarding';
import { ConnectOverlay } from './session/ConnectOverlay';
import { SessionView } from './session/SessionView';
import { IncomingBanner, PasswordDialog, HostAuthDialog } from './session/SessionDialogs';

function useSystemDark(): boolean {
  const [dark, setDark] = useState(
    () => typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches,
  );
  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const fn = (e: MediaQueryListEvent) => setDark(e.matches);
    mq.addEventListener('change', fn);
    return () => mq.removeEventListener('change', fn);
  }, []);
  return dark;
}

export function App() {
  const init = useApp((s) => s.init);
  const booted = useApp((s) => s.booted);
  const snapshot = useApp((s) => s.snapshot);
  const page = useApp((s) => s.page);
  const toasts = useApp((s) => s.toasts);
  const dismissToast = useApp((s) => s.dismissToast);
  const started = useRef(false);
  const systemDark = useSystemDark();

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void init();
  }, [init]);

  const theme = snapshot?.settings.theme ?? 'light';
  const resolved = theme === 'system' ? (systemDark ? 'dark' : 'light') : theme;

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', resolved);
    document.documentElement.setAttribute('data-accent', snapshot?.settings.accent ?? 'clay');
    document.documentElement.setAttribute('data-style', snapshot?.settings.uiStyle ?? 'claude');
  }, [resolved, snapshot?.settings.accent, snapshot?.settings.uiStyle]);

  useEffect(() => {
    const reduce = !!snapshot?.settings.reduceMotion;
    document.documentElement.classList.toggle('reduce-motion', reduce);
  }, [snapshot?.settings.reduceMotion]);

  if (!booted) return <BootScreen />;

  if (!snapshot) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-4 bg-bg">
        <div className="flex h-11 w-11 items-center justify-center rounded-full border border-line bg-surface text-warn">
          <AlertTriangle size={18} />
        </div>
        <div className="font-serif text-[20px] text-ink">无法读取本机状态</div>
        <p className="max-w-[320px] text-center text-[12px] leading-relaxed text-ink-3">
          后台服务可能尚未就绪。重启应用后重试；若问题持续，请查看日志目录。
        </p>
        <Button variant="secondary" icon={<RotateCw size={13} />} onClick={() => window.location.reload()}>
          重新载入
        </Button>
      </div>
    );
  }

  if (snapshot.firstRun) {
    return (
      <>
        <Onboarding />
        <Toaster toasts={toasts} onDismiss={dismissToast} />
      </>
    );
  }

  const session = snapshot.session;

  return (
    <div className="flex h-full flex-col overflow-hidden bg-bg">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="relative min-w-0 flex-1 overflow-y-auto">
          <div key={page} className="anim-fade-in min-h-full">
            {page === 'home' && <Home />}
            {page === 'devices' && <Devices />}
            {page === 'history' && <History />}
            {page === 'ssh' && <Ssh />}
            {page === 'ai' && <AI />}
            {page === 'settings' && <Settings />}
          </div>
        </main>
      </div>

      {session && session.direction === 'outgoing' && session.phase === 'connected' && (
        <SessionView session={session} />
      )}
      {session &&
        session.direction === 'outgoing' &&
        session.phase !== 'connected' &&
        session.phase !== 'ended' && <ConnectOverlay session={session} />}

      <PasswordDialog />
      <HostAuthDialog />
      <IncomingBanner />
      <Toaster toasts={toasts} onDismiss={dismissToast} lifted={Boolean(session)} />
    </div>
  );
}
