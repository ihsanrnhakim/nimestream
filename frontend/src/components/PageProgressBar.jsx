import { useEffect, useRef, useState } from 'react';
import { useLocation } from 'react-router-dom';

export default function PageProgressBar() {
  const { pathname, search } = useLocation();
  const progressRef = useRef(null);
  const [visible, setVisible] = useState(false);
  const activeFetches = useRef(0);
  const hideTimer = useRef(null);
  const creepTimer = useRef(null);

  useEffect(() => {
    const el = progressRef.current;
    if (!el) return;

    const onDone = () => {
      clearTimeout(hideTimer.current);
      hideTimer.current = setTimeout(() => {
        setVisible(false);
      }, 650);
    };
    el.addEventListener('sakuga:done', onDone);
    return () => {
      el.removeEventListener('sakuga:done', onDone);
      clearTimeout(hideTimer.current);
    };
  }, []);

  useEffect(() => {
    const origFetch = window.fetch.bind(window);
    window.fetch = async (...args) => {
      const url = typeof args[0] === 'string' ? args[0] : args[0]?.url || '';
      const isApi = url.startsWith('/api/') && !url.includes('/api/img');
      if (!isApi) return origFetch(...args);

      activeFetches.current += 1;
      clearTimeout(hideTimer.current);
      setVisible(true);
      const el = progressRef.current;
      if (el && typeof el.set === 'function') {
        el.set(0.45);
      }

      try {
        return await origFetch(...args);
      } finally {
        activeFetches.current = Math.max(0, activeFetches.current - 1);
        if (activeFetches.current === 0) {
          const prog = progressRef.current;
          if (prog && typeof prog.set === 'function') {
            prog.set(1);
          } else {
            setVisible(false);
          }
        }
      }
    };

    return () => {
      window.fetch = origFetch;
    };
  }, []);

  useEffect(() => {
    clearTimeout(hideTimer.current);
    clearTimeout(creepTimer.current);

    const el = progressRef.current;
    if (el && typeof el.reset === 'function') {
      el.reset();
    }
    setVisible(true);
    if (el && typeof el.set === 'function') {
      el.set(0.35);
    }

    creepTimer.current = setTimeout(() => {
      if (activeFetches.current === 0) {
        const prog = progressRef.current;
        if (prog && typeof prog.set === 'function') {
          prog.set(1);
        } else {
          setVisible(false);
        }
      }
    }, 280);

    return () => clearTimeout(creepTimer.current);
  }, [pathname, search]);

  return (
    <div
      aria-hidden={!visible}
      style={{
        position: 'fixed',
        bottom: '12px',
        left: '50%',
        transform: 'translateX(-50%)',
        zIndex: 9998,
        pointerEvents: 'none',
        opacity: visible ? 1 : 0,
        transition: 'opacity 0.25s ease',
      }}
    >
      <sakuga-progress
        ref={progressRef}
        label="Memuat halaman"
        done-label="Siap ✓"
      ></sakuga-progress>
    </div>
  );
}
