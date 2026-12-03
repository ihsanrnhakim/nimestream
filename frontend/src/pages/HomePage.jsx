import { useState, useEffect } from 'react';
import AnimeGrid from '../components/AnimeGrid';
import ResumeWatchingBlock from '../components/ResumeWatchingBlock';

export default function HomePage() {
  const [ongoing, setOngoing] = useState([]);
  const [completed, setCompleted] = useState([]);
  const [latestBatch, setLatestBatch] = useState([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    Promise.allSettled([
      fetch('/api/ongoing').then((r) => (r.ok ? r.json() : [])),
      fetch('/api/completed').then((r) => (r.ok ? r.json() : [])),
      fetch('/api/kusonime/latest?page=1').then((r) => (r.ok ? r.json() : { items: [] })),
    ]).then(([onRes, compRes, kusoRes]) => {
      if (onRes.status === 'fulfilled' && Array.isArray(onRes.value)) setOngoing(onRes.value);
      if (compRes.status === 'fulfilled' && Array.isArray(compRes.value)) setCompleted(compRes.value);
      if (kusoRes.status === 'fulfilled' && Array.isArray(kusoRes.value?.items)) {
        setLatestBatch(kusoRes.value.items);
      }
      setLoading(false);
    });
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

      {loading ? (
        <div className="section-wrapper" style={{ textAlign: 'center', padding: '3rem 1rem' }}>
          <p style={{ color: 'var(--text-muted)', fontWeight: 700 }}>Memuat daftar anime...</p>
        </div>
      ) : (
        <>
          <AnimeGrid title="Anime On-Going Terbaru" items={ongoing} moreLink="/ongoing-anime" />
          <AnimeGrid title="Anime Completed Terbaru" items={completed} moreLink="/complete-anime" />
          {latestBatch.length > 0 && (
            <AnimeGrid
              title="Anime Batch Terbaru"
              items={latestBatch}
              isBatch={true}
              moreLink="/batch-list"
            />
          )}
        </>
      )}
    </main>
  );
}
