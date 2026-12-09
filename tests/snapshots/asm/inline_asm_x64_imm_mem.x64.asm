
inline_asm_x64_imm_mem.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x18, %rsp
               	movabsq	$0x1122334455667788, %rax # imm = 0x1122334455667788
               	movq	%rax, 0x8(%rsp)
               	leaq	0x8(%rsp), %rax
               	xorb	$-0x80, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455667708, %r11 # imm = 0x1122334455667708
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	addb	$0x8, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455667710, %r11 # imm = 0x1122334455667710
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	orb	$0xf, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x112233445566771f, %r11 # imm = 0x112233445566771F
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	andb	$-0x10, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455667710, %r11 # imm = 0x1122334455667710
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	subb	$0x10, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455667700, %r11 # imm = 0x1122334455667700
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	stc
               	adcb	$0x0, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455667701, %r11 # imm = 0x1122334455667701
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	stc
               	sbbb	$0x0, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455667700, %r11 # imm = 0x1122334455667700
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	movb	$0x2a, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x112233445566772a, %r11 # imm = 0x112233445566772A
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	xorw	$0x8000, (%rax)         # imm = 0x8000
               	movq	0x8(%rsp), %rax
               	movabsq	$0x112233445566f72a, %r11 # imm = 0x112233445566F72A
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	addw	$0x2, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x112233445566f72c, %r11 # imm = 0x112233445566F72C
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	movw	$0x2a2a, (%rax)         # imm = 0x2A2A
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455662a2a, %r11 # imm = 0x1122334455662A2A
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rcx
               	testb	$0x1, (%rcx)
               	sete	%al
               	andq	$0xff, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rcx
               	cmpb	$0x2a, (%rcx)
               	sete	%al
               	andq	$0xff, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	movl	$0x80, %ecx
               	xorb	%cl, (%rax)
               	movq	0x8(%rsp), %rax
               	movabsq	$0x1122334455662aaa, %r11 # imm = 0x1122334455662AAA
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x18, %rsp
               	retq
