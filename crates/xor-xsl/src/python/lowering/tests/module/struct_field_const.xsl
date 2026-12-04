BASE = u32(2)
WIDTH = BASE + u32(1)

class Row:
    values: array[u32, WIDTH]

input_row: Row = storage(group=0, binding=0, access="read")
output_words: array[u32] = storage(group=0, binding=1, access="read_write")

@compute(workgroup_size=(1, 1, 1))
def main() -> None:
    output_words[0] = input_row.values[0] + input_row.values[1] + input_row.values[2] + u32(len(input_row.values))
