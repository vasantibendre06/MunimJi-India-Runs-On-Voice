// Self-learning status: first-try accuracy over the days, what was learned, and undo per lesson.
import { api } from '@/api/endpoints';
import type { Lesson } from '@/api/types';
import { Button, Card, Label, Row } from '@/components/ui';
import { useResource } from '@/state/useResource';

const pct = (x: number) => `${Math.round(x * 100)}%`;

function describe(l: Lesson): string {
  const learned = [
    ...l.itemAliases.map(([spoken, item]) => `'${spoken}' = ${item}`),
    ...(l.customerAlias ? [`'${l.customerAlias[0]}' = customer`] : []),
    ...(l.intentExample && l.guessedIntent !== l.finalIntent ? [`${l.guessedIntent} → ${l.finalIntent}`] : []),
  ];
  return learned.length ? learned.join(', ') : l.fixes.join(', ');
}

export function LearningCard() {
  const { data, refresh } = useResource(() => api.learning(), []);
  if (!data) return null;
  const days = data.byDay.slice(-7);
  return (
    <Card>
      <Label bold>MunimJi seekh raha hai</Label>
      <Label muted>
        {data.firstTryRate === null
          ? 'Abhi tak koi entry nahi. Jo bhi aap sudhaarenge, MunimJi yaad rakhega.'
          : `Pehli baar mein sahi: ${pct(data.firstTryRate)} · seekhe vaakya: ${data.learnedSentences} · seekhe shabd: ${data.learnedWords}`}
      </Label>
      {days.map((d) => (
        <Label key={d.day} size="small" muted>{`${d.day}: ${d.firstTryCorrect}/${d.entries} pehli baar sahi (${pct(d.firstTryCorrect / d.entries)})`}</Label>
      ))}
      {data.recent.slice(0, 10).map((l) => (
        <Row key={l.id}>
          <Label size="small">{`“${l.transcript}” — ${describe(l)}`}</Label>
          <Button kind="ghost" label="Bhool jao" onPress={async () => { await api.forgetLesson(l.id); void refresh(); }} />
        </Row>
      ))}
    </Card>
  );
}
