import { useState, useEffect } from 'react';
import { Link, useParams } from 'react-router-dom';
import EpisodeStreamPlayer from '../components/EpisodeStreamPlayer';
import WatchHistoryTracker from '../components/WatchHistoryTracker';

export default function EpisodePage() {
  const { slug } = useParams();
  const [episode, setEpisode] = useState(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setLoading(true);
    fetch(`/api/episode/${slug}`)
      .then((r) => (r.ok ? r.json() : null))
      .then((data) => {
        setEpisode(data);
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, [slug]);

  if (loading) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <p style={{ color: 'var(--text-muted)', fontWeight: 700 }}>Memuat video player...</p>
        </div>
      </main>
    );
  }

  if (!episode) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <h1>Episode tidak ditemukan</h1>
          <Link to="/" className="btn-download" style={{ marginTop: '1rem', display: 'inline-block' }}>
            Kembali ke Beranda
          </Link>
        </div>
      </main>
    );
  }

  return (
    <main>
      <WatchHistoryTracker
        animeTitle={episode.title}
        episodeTitle={episode.title}
        slug={slug}
        thumb={episode.thumb}
        source={episode.source || 'Otakudesu'}
      />
      <div className="section-wrapper">
        <EpisodeStreamPlayer episode={episode} slug={slug} />
      </div>
    </main>
  );
}
