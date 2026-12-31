import { multiply, turnX, turnY, turnZ, type Matrix, type PartName } from './model'

const still = turnX(0)
type Pose = Partial<Record<PartName, Matrix>>
const cape = (lift: number) => turnX(lift)

/** How the players of the wardrobe stand. */
const POSES: readonly Pose[] = [
  { rightArm: multiply(turnZ(-0.4), turnX(0.3)), leftArm: multiply(turnZ(0.4), turnX(0.3)), rightLeg: turnZ(-0.08), leftLeg: turnZ(0.08), cape: cape(0.16) },
  { rightArm: turnZ(-2.65), leftArm: turnZ(0.1), head: turnZ(0.07), cape: cape(0.13) },
  { rightArm: turnX(-0.55), leftArm: turnX(0.55), rightLeg: turnX(0.5), leftLeg: turnX(-0.5), cape: cape(0.38) },
  { rightArm: turnX(-0.07), leftArm: turnX(0.07), head: turnY(0.2), cape: cape(0.12) },
]
/** Always the same one for the same skin. */
export const poseOf = (number: number) => {
  const pose = POSES[Math.abs(number) % POSES.length] ?? {}
  return (part: PartName): Matrix => pose[part] ?? still
}
