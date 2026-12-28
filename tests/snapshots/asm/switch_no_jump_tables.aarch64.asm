
switch_no_jump_tables.aarch64:	file format elf64-littleaarch64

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

<main>:
               	mov	x1, #0x3                // =3
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x13
               	b.gt	<addr>
               	cmp	w1, #0xf
               	b.eq	<addr>
               	sub	x0, x1, #0x2
               	sub	x2, x1, #0x3
               	cmp	w1, #0xf
               	csel	x2, x0, x2, lt
               	cmp	w1, #0xb
               	b.lt	<addr>
               	cmp	w1, #0x10
               	b.lt	<addr>
               	cmp	w1, #0x12
               	b.lt	<addr>
               	cmp	w1, #0x13
               	b.lt	<addr>
               	mov	x0, #0x10               // =16
               	cmp	w0, w2
               	b.eq	<addr>
               	b	<addr>
               	mov	x0, #0xf                // =15
               	b	<addr>
               	cmp	w1, #0x11
               	b.lt	<addr>
               	mov	x0, #0xe                // =14
               	b	<addr>
               	mov	x0, #0xd                // =13
               	b	<addr>
               	cmp	w1, #0xd
               	b.lt	<addr>
               	cmp	w1, #0xe
               	b.lt	<addr>
               	cmp	w1, #0xe
               	b.eq	<addr>
               	mov	x0, #-0x1               // =-1
               	b	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	cmp	w1, #0xc
               	b.lt	<addr>
               	mov	x0, #0xa                // =10
               	b	<addr>
               	mov	x0, #0x9                // =9
               	b	<addr>
               	cmp	w1, #0x7
               	b.lt	<addr>
               	cmp	w1, #0x9
               	b.lt	<addr>
               	cmp	w1, #0xa
               	b.lt	<addr>
               	mov	x0, #0x8                // =8
               	b	<addr>
               	mov	x0, #0x7                // =7
               	b	<addr>
               	cmp	w1, #0x8
               	b.lt	<addr>
               	mov	x0, #0x6                // =6
               	b	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	cmp	w1, #0x5
               	b.lt	<addr>
               	cmp	w1, #0x6
               	b.lt	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	cmp	w1, #0x4
               	b.lt	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x0, #0x1                // =1
               	cmp	w0, w2
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret
