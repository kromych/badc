
sroa_const_index_local_array.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<rounds>:
               	ldp	x2, x3, [x0]
               	ldp	x4, x5, [x0, #0x10]
               	ldp	x6, x7, [x0, #0x20]
               	ldp	x8, x0, [x0, #0x30]
               	subs	w1, w1, #0x1
               	b.lt	<addr>
               	add	x9, x8, x0, lsl #1
               	add	x8, x7, x8, lsl #1
               	add	x7, x6, x7, lsl #1
               	add	x6, x5, x6, lsl #1
               	add	x5, x4, x5, lsl #1
               	add	x4, x3, x4, lsl #1
               	add	x3, x2, x3, lsl #1
               	eor	x2, x0, x2, lsl #1
               	mov	x0, x9
               	subs	w1, w1, #0x1
               	b.ge	<addr>
               	add	x1, x2, x3
               	add	x1, x1, x4
               	add	x1, x1, x5
               	add	x1, x1, x6
               	add	x1, x1, x7
               	add	x1, x1, x8
               	add	x0, x1, x0
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
