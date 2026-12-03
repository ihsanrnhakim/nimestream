import { useState, useEffect, useRef } from 'react';
import { showSakugaToast } from '../utils/sakuga';

export default function BookmarkButton({ anime }) {
  const [isBookmarked, setIsBookmarked] = useState(false);
  const btnRef = useRef(null);

  const activeSlug = anime.slug || '';

  useEffect(() => {
    if (!activeSlug) return;
    const watchlist = JSON.parse(localStorage.getItem('ns_watchlist') || '[]');
    setIsBookmarked(watchlist.some((item) => item.slug === activeSlug));
  }, [activeSlug]);

  const toggleBookmark = () => {
    if (!activeSlug) return;
    const watchlist = JSON.parse(localStorage.getItem('ns_watchlist') || '[]');
    let updated;

    if (isBookmarked) {
      updated = watchlist.filter((item) => item.slug !== activeSlug);
      setIsBookmarked(false);
      showSakugaToast('Dihapus dari Watchlist');
    } else {
      const newItem = {
        title: anime.title,
        slug: activeSlug,
        thumb: anime.thumb,
        rating: anime.info?.rating || anime.info?.score || anime.rating || '?',
        status: anime.info?.status || anime.status || '?',
        addedAt: Date.now(),
      };
      updated = [newItem, ...watchlist];
      setIsBookmarked(true);
      if (btnRef.current && typeof btnRef.current.done === 'function') {
        btnRef.current.done();
      }
      showSakugaToast('Tersimpan di Watchlist!');
    }

    localStorage.setItem('ns_watchlist', JSON.stringify(updated));
    window.dispatchEvent(new Event('watchlist-updated'));
  };

  return (
    <sakuga-button
      ref={btnRef}
      onClick={toggleBookmark}
      variant={isBookmarked ? 'secondary' : undefined}
      style={{ display: 'inline-block' }}
    >
      {isBookmarked ? '★ Tersimpan di Watchlist' : '☆ Tambah ke Watchlist'}
    </sakuga-button>
  );
}
