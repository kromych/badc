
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
               	sub	x9, x1, #0x1
               	cmp	w1, #0x0
               	b.le	<addr>
               	add	x1, x8, x0, lsl #1
               	add	x8, x7, x8, lsl #1
               	add	x7, x6, x7, lsl #1
               	add	x6, x5, x6, lsl #1
               	add	x5, x4, x5, lsl #1
               	add	x4, x3, x4, lsl #1
               	add	x3, x2, x3, lsl #1
               	eor	x2, x0, x2, lsl #1
               	mov	x0, x1
               	mov	x1, x9
               	sub	x9, x1, #0x1
               	cmp	w1, #0x0
               	b.gt	<addr>
               	add	x1, x2, x3
               	add	x1, x1, x4
               	add	x1, x1, x5
               	add	x1, x1, x6
               	add	x1, x1, x7
               	add	x1, x1, x8
               	add	x0, x1, x0
               	ret

<main>:
               	mov	x0, #0x7                // =7
               	mov	x1, #0x1118             // =4376
               	mov	x2, #0x2229             // =8745
               	mov	x3, #0x333a             // =13114
               	mov	x4, #0x444b             // =17483
               	mov	x5, #0x555c             // =21852
               	mov	x6, #0x666d             // =26221
               	mov	x7, #0x777e             // =30590
               	mov	x8, #0x5                // =5
               	sub	x9, x8, #0x1
               	add	x8, x6, x7, lsl #1
               	add	x6, x5, x6, lsl #1
               	add	x5, x4, x5, lsl #1
               	add	x4, x3, x4, lsl #1
               	add	x3, x2, x3, lsl #1
               	add	x2, x1, x2, lsl #1
               	add	x1, x0, x1, lsl #1
               	eor	x0, x7, x0, lsl #1
               	mov	x7, x8
               	mov	x8, x9
               	sub	x9, x8, #0x1
               	cmp	w8, #0x0
               	b.gt	<addr>
               	add	x0, x0, x1
               	add	x0, x0, x2
               	add	x0, x0, x3
               	add	x0, x0, x4
               	add	x0, x0, x5
               	add	x0, x0, x6
               	add	x0, x0, x7
               	mov	x17, #0xbf84            // =49028
               	movk	x17, #0x14e, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret
