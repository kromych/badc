
copy_out_of_an_object_in_a_reused_frame_cell.aarch64:	file format elf64-littleaarch64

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

<copy_second>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x8]
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x0, x0, #0x8
               	ldr	x16, [x0]
               	str	x16, [x1]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w2, [x1]
               	mov	x0, #0x1                // =1
               	cbnz	w2, <addr>
               	ldr	w0, [x1, #0x4]
               	mov	x17, #0x866             // =2150
               	movk	x17, #0x6605, lsl #16
               	cmp	w0, w17
               	cset	x0, ne
               	ldp	x29, x30, [sp], #0x10
               	ret
