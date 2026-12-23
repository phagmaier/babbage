# Levels for the first version

Status: accepted. Covers chapters 1 to 3 of the [spec](SPEC.md). 29 levels.

"Unlocks" is what the player keeps and reuses. "Blame" is the game's early word for gradient. Level 2.6 introduces the real term.

## Chapter 1: Prediction machine

Babbage is silent. Ends with a machine tuned by hand, slowly enough that the player wants a better way.

| Level | Goal | Idea taught | Unlocks |
| --- | --- | --- | --- |
| 1.1 One dial | Turn a dial until input × dial matches the examples | Weight | Dial, Multiply |
| 1.2 A head start | Match examples that don't start at zero | Bias | Add |
| 1.3 How wrong? | Build a part that turns a guess and an answer into one error number | Squared error, and why plain differences cancel out | Error |
| 1.4 The whole pile | Score the machine on every example at once | Average loss over data | Average error |
| 1.5 More clues | Predict from three inputs, each with its own dial | Weighted sum | Several dials |
| 1.6 Bundles | Do the same with wires that carry lists | Vectors, dot product | Total, Dot, Neuron |
| 1.7 Tune it by hand | Get the error of a many-dial machine below a limit | Why hand tuning doesn't scale | Chapter machine, best error |

## Chapter 2: Learning

Babbage still can't speak, but its dials begin to move by themselves.

| Level | Goal | Idea taught | Unlocks |
| --- | --- | --- | --- |
| 2.1 Which way is down? | Use nudges to find which way to turn one dial | Slope | Nudge tool |
| 2.2 How big a step? | Reach the bottom without crawling or overshooting | Gradient descent, learning rate | Step |
| 2.3 Pass it on | Send blame back through Add | Local gradients | Add, backward |
| 2.4 Blame the inputs | Send blame back through Multiply | Product rule | Multiply, backward |
| 2.5 Where blame begins | Work out the first blame signal from Error | Derivative of a square | Error, backward |
| 2.6 The chain | Connect backward parts so blame reaches every dial in a Neuron | Chain rule, backpropagation, the word "gradient" | Total, backward; Neuron, backward |
| 2.7 Two roads | Handle a value that feeds two places | Gradients add up | Split, backward |
| 2.8 The loop | Put guess, blame, turn, and clear into a working order | Training loop, clearing old gradients | Trainer |
| 2.9 Hands off | Let Babbage solve level 1.7 by itself | Learning beats hand tuning | Learning machine |
| 2.10 The bend | Solve a pattern no straight line can separate | Nonlinearity, hidden layer | Bend, Layer |

## Chapter 3: Guessing the next letter

Ends with Babbage's first words.

| Level | Goal | Idea taught | Unlocks |
| --- | --- | --- | --- |
| 3.1 Letters in | Turn a letter or the end mark into a list of 27 numbers | One-hot encoding | Letter input |
| 3.2 What comes next? | Turn letter-pair counts into chances | Conditional probability | Count table |
| 3.3 Roll the dice | Write code that picks a letter according to its chance | Sampling. First code level | Picker |
| 3.4 Surprise | Build a part that scores how surprising a letter was | Negative log probability | Surprise |
| 3.5 The best possible score | Find the average surprise of a letter source | Entropy | Entropy meter |
| 3.6 Scores to chances | Turn any list of scores into chances | Softmax | Softmax |
| 3.7 Grade the guess | Score a list of chances against the real next letter | Cross-entropy | Letter error |
| 3.8 Blame the scores | Send blame back through Softmax and Letter error together | Gradient is prediction minus truth | Letter error, backward |
| 3.9 It learned to count | Train a one-letter model and compare it with the count table | Learning rediscovers the counts | Letter model |
| 3.10 Longer memory | Use the last three letters and a hidden layer to lower the error | Context | Name model |
| 3.11 Learned or memorized? | Choose settings using names kept out of training | Overfitting, held-out data | Test split |
| 3.12 First words | Write the loop that generates names, and set how adventurous it is | Text generation, temperature | Babbage's voice |

## Skip challenges

A short challenge unlocks the parts from these topics for players who already know them:

- Vectors: 1.5 and 1.6
- Slopes and steps: 2.1 and 2.2
- Probability and sampling: 3.2 and 3.3
- Surprise and entropy: 3.4 and 3.5
