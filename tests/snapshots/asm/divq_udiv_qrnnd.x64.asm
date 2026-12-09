
divq_udiv_qrnnd.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	movl	$0x64, %eax
               	xorl	%edx, %edx
               	movl	$0x7, %ecx
               	divq	%rcx
               	movq	%rdx, 0x8(%rsp)
               	cmpq	$0xe, %rax
               	jne	<addr>
               	movq	0x8(%rsp), %rax
               	cmpq	$0x2, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0xf4240, %eax          # imm = 0xF4240
               	xorl	%edx, %edx
               	movl	$0x3e8, %ecx            # imm = 0x3E8
               	divq	%rcx
               	movq	%rdx, 0x8(%rsp)
               	cmpq	$0x3e8, %rax            # imm = 0x3E8
               	jne	<addr>
               	cmpq	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	movl	$0x2, %ecx
               	divq	%rcx
               	movq	%rdx, 0x8(%rsp)
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	movl	$0x3, %ecx
               	divq	%rcx
               	movq	%rdx, 0x8(%rsp)
               	movabsq	$0x5555555555555555, %r11 # imm = 0x5555555555555555
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	0x8(%rsp), %rax
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	movq	$-0x7, %rax
               	movq	$-0x1, %rdx
               	movl	$0x2, %ecx
               	idivq	%rcx
               	movq	%rdx, 0x10(%rsp)
               	cmpq	$-0x3, %rax
               	jne	<addr>
               	movq	0x10(%rsp), %rax
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x7, %eax
               	xorl	%edx, %edx
               	movq	$-0x2, %rcx
               	idivq	%rcx
               	movq	%rdx, 0x10(%rsp)
               	cmpq	$-0x3, %rax
               	jne	<addr>
               	movq	0x10(%rsp), %rax
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	movl	$0x10, %ecx
               	divl	%ecx
               	movl	%edx, 0x18(%rsp)
               	cmpl	$0x10000000, %eax       # imm = 0x10000000
               	jne	<addr>
               	cmpl	$0x0, 0x18(%rsp)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x12c, %eax            # imm = 0x12C
               	movl	$0x7, %ecx
               	divb	%cl
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0x62a, %eax            # imm = 0x62A
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
