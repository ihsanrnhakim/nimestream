import { useState, useEffect, useRef } from 'react';
import { Link } from 'react-router-dom';
import { showSakugaToast } from '../utils/sakuga';

export default function RiwayatPage() {
  const [tab, setTab] = useState('history');
  const [history, setHistory] = useState([]);
  const [watchlist, setWatchlist] = useState([]);
  const tabsRef = useRef(null);

  const loadStorage = () => {
    try {
      setHistory(JSON.parse(localStorage.getItem('ns_watch_history') || '[]'));
      setWatchlist(JSON.parse(localStorage.getItem('ns_watchlist') || '[]'));
    } catch {
      setHistory([]);
      setWatchlist([]);
    }
  };

  useEffect(() => {
    loadStorage();
    window.addEventListener('watchlist-updated', loadStorage);
    return () => window.removeEventListener('watchlist-updated', loadStorage);
  }, []);

  useEffect(() => {
    const el = tabsRef.current;
    if (!el) return;
    const onChange = (e) => {
      const idx = e.detail?.index ?? 0;
      setTab(idx === 0 ? 'history' : 'watchlist');
    };
    el.addEventListener('change', onChange);
    return () => el.removeEventListener('change', onChange);
  }, []);

  const clearHistory = () => {
    localStorage.removeItem('ns_watch_history');
    setHistory([]);
    showSakugaToast('Riwayat tontonan dibersihkan!');
  };

  return (
    <main>
      <div className="section-wrapper">
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '1rem', marginBottom: '1.25rem' }}>
          <h1 className="section-title" style={{ margin: 0 }}>Riwayat &amp; Watchlist</h1>
          <div style={{ display: 'flex', alignItems: 'center', gap: '0.75rem', flexWrap: 'wrap' }}>
            <sakuga-tabs ref={tabsRef} label="Riwayat">
              <option value="history">Riwayat Nonton</option>
              <option value="watchlist">Watchlist</option>
            </sakuga-tabs>
            {tab === 'history' && history.length > 0 && (
              <sakuga-button variant="secondary" onClick={clearHistory}>
                Hapus Riwayat
              </sakuga-button>
            )}
          </div>
        </div>

        {tab === 'history' ? (
          history.length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>Belum ada riwayat tontonan.</p>
          ) : (
            <div className="anime-grid">
              {history.map((item, idx) => (
                <Link key={idx} to={`/episode/${item.slug}`} className="anime-card">
                  <div className="card-img-wrapper">
                    <img
                      src={item.thumb ? `/api/img?url=${encodeURIComponent(item.thumb)}` : '/placeholder.svg'}
                      alt={item.animeTitle}
                      className="card-img"
                      loading="lazy"
                    />
                    <div className="card-badge">{item.episodeTitle}</div>
                  </div>
                  <div className="card-info">
                    <h3 className="card-title">{item.animeTitle}</h3>
                  </div>
                </Link>
              ))}
            </div>
          )
        ) : watchlist.length === 0 ? (
          <p style={{ color: 'var(--text-muted)' }}>Watchlist masih kosong.</p>
        ) : (
          <div className="anime-grid">
            {watchlist.map((item, idx) => (
              <Link key={idx} to={`/anime/${item.slug}`} className="anime-card">
                <div className="card-img-wrapper">
                  <img
                    src={item.thumb ? `/api/img?url=${encodeURIComponent(item.thumb)}` : '/placeholder.svg'}
                    alt={item.title}
                    className="card-img"
                    loading="lazy"
                  />
                  {item.status && <div className="card-badge">{item.status}</div>}
                </div>
                <div className="card-info">
                  <h3 className="card-title">{item.title}</h3>
                </div>
              </Link>
            ))}
          </div>
        )}
      </div>
    </main>
  );
}
