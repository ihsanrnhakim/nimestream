import { useState, useMemo } from 'react';
import { Link } from 'react-router-dom';

export default function EpisodeBox({ episodes = [], animeTitle = '' }) {
  const [search, setSearch] = useState('');
  const [order, setOrder] = useState('desc');

  const cleanEpisodeTitle = (rawTitle) => {
    if (!rawTitle) return '';
    let cleaned = rawTitle;
    if (animeTitle) {
      const escaped = animeTitle.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      cleaned = cleaned.replace(new RegExp(`^${escaped}\\s*`, 'i'), '');
    }
    cleaned = cleaned.replace(/subtitle indonesia/gi, '').replace(/sub indo/gi, '').trim();
    return cleaned || rawTitle;
  };

  const filtered = useMemo(() => {
    const list = order === 'desc' ? [...episodes].reverse() : [...episodes];
    if (!search.trim()) return list;
    const q = search.toLowerCase();
    return list.filter((ep) => (ep.title || '').toLowerCase().includes(q));
  }, [episodes, order, search]);

  return (
    <div className="episode-box">
      <div className="episode-box-nav">
        <span className="episode-box-count">
          {filtered.length} / {episodes.length} Episode
        </span>
        <div style={{ display: 'flex', alignItems: 'center', gap: '0.5rem' }}>
          <div className="episode-search-wrap">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
              <circle cx="11" cy="11" r="8" />
              <path d="m21 21-4.35-4.35" />
            </svg>
            <input
              type="text"
              placeholder="Cari episode..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="episode-search-input"
            />
          </div>
          <button
            onClick={() => setOrder((o) => (o === 'desc' ? 'asc' : 'desc'))}
            className="episode-order-btn"
            title={order === 'desc' ? 'Terbaru dulu' : 'Terlama dulu'}
          >
            <span style={{ fontSize: '0.72rem' }}>
              {order === 'desc' ? '↓ Terbaru' : '↑ Terlama'}
            </span>
          </button>
        </div>
      </div>

      <div className="episode-scroll-list">
        {filtered.length === 0 ? (
          <p style={{ color: 'var(--text-muted)', fontSize: '0.85rem', padding: '1rem', textAlign: 'center' }}>
            Episode tidak ditemukan.
          </p>
        ) : (
          filtered.map((ep, idx) => (
            <Link key={ep.slug || idx} to={`/episode/${ep.slug}`} className="episode-item">
              <span className="episode-title">{cleanEpisodeTitle(ep.title)}</span>
              <span className="episode-date">{ep.date}</span>
            </Link>
          ))
        )}
      </div>
    </div>
  );
}
