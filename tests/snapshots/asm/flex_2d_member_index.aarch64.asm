
flex_2d_member_index.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, sp
               	mov	x1, #0x4                // =4
               	str	xzr, [sp, #0x8]
               	str	xzr, [sp, #0x10]
               	str	wzr, [sp, #0x18]
               	str	x1, [sp]
               	mov	x1, #0x100              // =256
               	strh	w1, [sp, #0x4]
               	mov	x1, #0x302              // =770
               	strh	w1, [sp, #0x6]
               	mov	x1, #0x504              // =1284
               	strh	w1, [sp, #0x8]
               	mov	x1, #0x1110             // =4368
               	strh	w1, [sp, #0xa]
               	mov	x1, #0x1312             // =4882
               	strh	w1, [sp, #0xc]
               	mov	x1, #0x1514             // =5396
               	strh	w1, [sp, #0xe]
               	mov	x1, #0x2120             // =8480
               	strh	w1, [sp, #0x10]
               	mov	x1, #0x2322             // =8994
               	strh	w1, [sp, #0x12]
               	mov	x1, #0x2524             // =9508
               	strh	w1, [sp, #0x14]
               	mov	x1, #0x3130             // =12592
               	strh	w1, [sp, #0x16]
               	mov	x1, #0x3332             // =13106
               	strh	w1, [sp, #0x18]
               	mov	x1, #0x3534             // =13620
               	strh	w1, [sp, #0x1a]
               	mov	x1, #0xab               // =171
               	strb	w1, [sp, #0x11]
               	add	x1, x0, #0x4
               	add	x0, x0, #0x16
               	sub	x0, x0, x1
               	cmp	x0, #0x12
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, x1, #0x18
               	mov	x1, sp
               	sub	x0, x0, x1
               	cmp	x0, #0x1c
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	wzr, [sp]
               	str	wzr, [sp, #0x4]
               	str	wzr, [sp, #0x8]
               	str	wzr, [sp, #0xc]
               	str	wzr, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	str	wzr, [sp, #0x14]
               	mov	x2, #0x4d               // =77
               	str	w2, [sp, #0x18]
               	add	x2, x1, #0x2
               	add	x1, x1, #0x18
               	sub	x1, x1, x2
               	asr	x1, x1, #1
               	cmp	x1, #0xb
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
