import React from 'react';
import { MathHtml } from '../common/MathText';
import styles from './CardBack.module.css';

/** The answer side of a flashcard, shown the same way when reviewing and studying. */
export const CardBack: React.FC<{ html: string }> = ({ html }) => (
  <MathHtml html={html} style={{ fontSize: 15, lineHeight: 1.6, whiteSpace: 'pre-wrap' }} className={styles.cardBackContent} />
);
