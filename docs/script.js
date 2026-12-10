const revealTargets = document.querySelectorAll('.principles article, .boot-card, .completed-list article, .timeline article');

revealTargets.forEach((element) => {
  element.style.opacity = '0';
  element.style.transform = 'translateY(18px)';
  element.style.transition = 'opacity 600ms ease, transform 600ms ease';
});

const revealObserver = new IntersectionObserver((entries) => {
  entries.forEach((entry) => {
    if (!entry.isIntersecting) return;
    entry.target.style.opacity = '1';
    entry.target.style.transform = 'translateY(0)';
    revealObserver.unobserve(entry.target);
  });
}, { threshold: 0.16 });

revealTargets.forEach((element) => revealObserver.observe(element));
