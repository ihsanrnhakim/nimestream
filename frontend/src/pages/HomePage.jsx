import { useState, useEffect } from 'react';
import AnimeGrid from '../components/AnimeGrid';
import ResumeWatchingBlock from '../components/ResumeWatchingBlock';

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
      </div>

      <ResumeWatchingBlock />

      {loadingOngoing && ongoing.length === 0 ? (
        <div className="section-wrapper" style={{ textAlign: 'center', padding: '2rem 1rem' }}>
          <p style={{ color: 'var(--text-muted)', fontWeight: 700 }}>Memuat Anime On-Going...</p>
        </div>
      ) : (
        <AnimeGrid title="Anime On-Going Terbaru" items={ongoing} moreLink="/ongoing-anime" />
      )}

      {loadingCompleted && completed.length === 0 ? (
        <div className="section-wrapper" style={{ textAlign: 'center', padding: '1.5rem 1rem' }}>
          <p style={{ color: 'var(--text-muted)', fontWeight: 700 }}>Memuat Anime Completed...</p>
        </div>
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
