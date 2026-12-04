import { useState, useEffect } from 'react';
import AnimeGrid from '../components/AnimeGrid';
import ResumeWatchingBlock from '../components/ResumeWatchingBlock';

function SkeletonSection({ title }) {
  return (
    <div className="section-wrapper">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '0.75rem' }}>
        <h2 className="section-title" style={{ marginBottom: 0 }}>{title}</h2>
      </div>
      <div className="anime-grid">
        {Array.from({ length: 12 }).map((_, i) => (
          <div key={i} className="anime-card" aria-hidden="true">
            <div className="card-img-wrapper" style={{ background: 'var(--bg-surface)' }} />
            <div className="card-info">
              <div style={{ height: '14px', width: '85%', background: 'var(--bg-surface)', borderRadius: '4px', marginBottom: '6px' }} />
              <div style={{ height: '12px', width: '50%', background: 'var(--bg-surface)', borderRadius: '4px' }} />
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

export default function HomePage() {
  const [ongoing, setOngoing] = useState([]);
  const [completed, setCompleted] = useState([]);
  const [latestBatch, setLatestBatch] = useState([]);
  const [loadingOngoing, setLoadingOngoing] = useState(true);
  const [loadingCompleted, setLoadingCompleted] = useState(true);

  useEffect(() => {
    fetch('/api/ongoing')
      .then((r) => (r.ok ? r.json() : []))
      .then((data) => {
        if (Array.isArray(data)) setOngoing(data);
      })
      .catch(() => {})
      .finally(() => setLoadingOngoing(false));

    fetch('/api/completed')
      .then((r) => (r.ok ? r.json() : []))
      .then((data) => {
        if (Array.isArray(data)) setCompleted(data);
      })
      .catch(() => {})
      .finally(() => setLoadingCompleted(false));

    fetch('/api/kusonime/latest?page=1')
      .then((r) => (r.ok ? r.json() : { items: [] }))
      .then((data) => {
        if (Array.isArray(data?.items)) setLatestBatch(data.items);
      })
      .catch(() => {});
  }, []);

  return (
    <main>
      <div className="hero-banner">
        <h1 className="hero-title">
          Nonton Anime <span>Subtitle Indonesia</span>
        </h1>
        <p className="hero-desc">
          Temukan koleksi anime favoritmu mulai dari yang sedang tayang (ongoing) hingga yang sudah
          tamat lengkap secara gratis dengan kualitas terbaik.
        </p>
        <div style={{ marginTop: '1.1rem' }}>
          <sakuga-button
            onClick={() => window.open('https://kuroyomi.my.id', '_blank', 'noopener,noreferrer')}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: '0.45rem' }}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                <path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z" />
                <path d="M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z" />
              </svg>
              Baca Komik, Manga, Manhwa &amp; Manhua di Kuroyomi
            </span>
          </sakuga-button>
        </div>
      </div>

      <ResumeWatchingBlock />

      {loadingOngoing && ongoing.length === 0 ? (
        <SkeletonSection title="Anime On-Going Terbaru" />
      ) : (
        <AnimeGrid
          title="Anime On-Going Terbaru"
          items={ongoing}
          moreLink="/ongoing-anime"
          isPrioritySection={true}
        />
      )}

      {loadingCompleted && completed.length === 0 ? (
        <SkeletonSection title="Anime Completed Terbaru" />
      ) : (
        <AnimeGrid title="Anime Completed Terbaru" items={completed} moreLink="/complete-anime" />
      )}

      {latestBatch.length > 0 && (
        <AnimeGrid
          title="Anime Batch Terbaru"
          items={latestBatch}
          isBatch={true}
          moreLink="/batch-list"
        />
      )}
    </main>
  );
}
