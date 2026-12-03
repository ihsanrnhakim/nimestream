import { useState, useEffect } from 'react';
import { Link, useParams } from 'react-router-dom';
import BookmarkButton from '../components/BookmarkButton';
import SynopsisBox from '../components/SynopsisBox';
import KusonimeBatchLink from '../components/KusonimeBatchLink';
import EpisodeBox from '../components/EpisodeBox';

export default function AnimeDetailPage() {
  const { slug } = useParams();
  const [anime, setAnime] = useState(null);
  const [loading, setLoading] = useState(true);
  const [notFound, setNotFound] = useState(false);

  useEffect(() => {
    setLoading(true);
    setNotFound(false);
    fetch(`/api/anime/${slug}`)
      .then((r) => {
        if (r.status === 404) {
          setNotFound(true);
          return null;
        }
        return r.ok ? r.json() : null;
      })
      .then((data) => {
        if (!data) setNotFound(true);
        setAnime(data);
        setLoading(false);
      })
      .catch(() => {
        setNotFound(true);
        setLoading(false);
      });
  }, [slug]);

  if (loading) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <p style={{ color: 'var(--text-muted)', fontWeight: 700 }}>Memuat detail anime...</p>
        </div>
      </main>
    );
  }

  if (notFound || !anime) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <h1>Anime tidak ditemukan</h1>
          <Link to="/" className="btn-download" style={{ marginTop: '1rem', display: 'inline-block' }}>
            Kembali ke Beranda
          </Link>
        </div>
      </main>
    );
  }

  return (
    <main style={{ position: 'relative' }}>
      {anime.thumb && (
        <div
          className="detail-backdrop-bg"
          style={{
            backgroundImage: `url(/api/img?url=${encodeURIComponent(anime.thumb)})`,
          }}
        />
      )}

      <div className="detail-container" style={{ position: 'relative', zIndex: 1 }}>
        <div className="detail-sidebar">
          <img
            src={anime.thumb ? `/api/img?url=${encodeURIComponent(anime.thumb)}` : '/placeholder.svg'}
            alt={anime.title}
            className="detail-thumb"
          />

          <div className="info-box">
            {Object.entries(anime.info || {}).map(([key, value]) => (
              <div key={key} className="info-item">
                <span className="info-label" style={{ textTransform: 'capitalize' }}>
                  {key}
                </span>
                <span className="info-value">{value}</span>
              </div>
            ))}
          </div>
        </div>

        <div className="detail-main">
          <h1 className="section-title" style={{ fontSize: '1.6rem', marginBottom: '0.75rem' }}>
            {anime.title}
          </h1>

          {anime.genres && anime.genres.length > 0 && (
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: '0.4rem', marginBottom: '1.25rem' }}>
              {anime.genres.map((g, i) => (
                <Link
                  key={i}
                  to={`/genres/${g.toLowerCase().replace(/\s+/g, '-')}`}
                  className="btn-mirror"
                  style={{ fontSize: '0.75rem', padding: '0.25rem 0.6rem' }}
                >
                  {g}
                </Link>
              ))}
            </div>
          )}

          {anime.sinopsis && (
            <div style={{ marginBottom: '1.5rem' }}>
              <h2 className="section-title">Sinopsis</h2>
              <SynopsisBox htmlContent={anime.sinopsis} />
            </div>
          )}

          <div style={{ display: 'flex', gap: '1rem', flexWrap: 'wrap', marginBottom: '2rem', alignItems: 'center' }}>
            <BookmarkButton anime={{ ...anime, slug }} />

            {anime.batchSlug && (
              <Link to={`/batch/${anime.batchSlug}`} className="btn-candy" style={{ display: 'inline-flex' }}>
                📦 Download Batch Full Episode
              </Link>
            )}
          </div>

          <KusonimeBatchLink animeTitle={anime.title} />

          <div style={{ marginBottom: '2.5rem' }}>
            <h2 className="section-title">Daftar Episode</h2>
            {(anime.episodes || []).length === 0 ? (
              <p style={{ color: 'var(--text-muted)', fontSize: '0.9rem' }}>
                Belum ada episode yang dirilis.
              </p>
            ) : (
              <EpisodeBox episodes={anime.episodes} animeTitle={anime.title} />
            )}
          </div>
        </div>
      </div>
    </main>
  );
}
