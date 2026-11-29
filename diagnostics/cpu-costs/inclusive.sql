SELECT f.name, COUNT(DISTINCT w.sample_id) samples FROM walk w JOIN stack_profile_frame f ON f.id=w.frame_id GROUP BY f.name ORDER BY samples DESC LIMIT 500
