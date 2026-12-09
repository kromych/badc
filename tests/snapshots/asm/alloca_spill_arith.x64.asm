
alloca_spill_arith.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movl	$0x10000, %eax          # imm = 0x10000
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rax
               	subq	%r11, %rax
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rax, %rsp
               	movzbq	<rip>, %r15 # <addr>
               	movb	%r15b, (%rax)
               	movzbq	<rip>, %rdx # <addr>
               	movb	%dl, 0x1(%rax)
               	movzbq	<rip>, %rsi # <addr>
               	movb	%sil, 0x2(%rax)
               	movzbq	<rip>, %rdi # <addr>
               	movb	%dil, 0x3(%rax)
               	movzbq	<rip>, %r8 # <addr>
               	movb	%r8b, 0x4(%rax)
               	movzbq	<rip>, %r13 # <addr>
               	movb	%r13b, 0x5(%rax)
               	movzbq	<rip>, %rcx # <addr>
               	movb	%cl, 0xffff(%rax)
               	leaq	(%r15,%rdx), %r9
               	leaq	(%rsi,%rdi), %rcx
               	leaq	(%r8,%r13), %r10
               	leaq	(%r9,%r9,2), %r11
               	leaq	(%rcx,%rcx,4), %rbx
               	imulq	$0x7, %r10, %r14
               	cmpl	%ecx, %r9d
               	movq	%rbx, %r12
               	cmovlq	%r11, %r12
               	movq	%r11, -0x30(%rbp)
               	cmpl	%r10d, %ecx
               	movq	%r14, %r11
               	cmovlq	%rbx, %r11
               	movq	%r11, -0x18(%rbp)
               	movq	-0x30(%rbp), %r11
               	movq	%r11, -0x30(%rbp)
               	cmpl	%r9d, %r10d
               	movq	-0x30(%rbp), %r11
               	movq	%r10, -0x30(%rbp)
               	movq	%r11, %r10
               	cmovlq	%r14, %r10
               	movq	%r10, -0x20(%rbp)
               	movq	-0x30(%rbp), %r10
               	movq	%r10, -0x30(%rbp)
               	leal	(%r15,%rdx), %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%esi, %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%edi, %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%r8d, %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%r13d, %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%r9d, %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%ecx, %r10d
               	movq	%r10, -0x28(%rbp)
               	movq	-0x30(%rbp), %r10
               	movq	%r11, -0x30(%rbp)
               	movq	-0x28(%rbp), %r11
               	addl	%r10d, %r11d
               	movq	%r11, -0x28(%rbp)
               	movq	-0x30(%rbp), %r11
               	movq	%r10, -0x30(%rbp)
               	movq	-0x28(%rbp), %r10
               	addl	%r11d, %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%ebx, %r10d
               	movq	%r10, -0x28(%rbp)
               	addl	%r14d, %r10d
               	movq	%r10, -0x28(%rbp)
               	movq	%r12, %r10
               	movq	-0x28(%rbp), %r12
               	addl	%r10d, %r12d
               	addl	-0x18(%rbp), %r12d
               	addl	-0x20(%rbp), %r12d
               	cmpl	%edx, %r15d
               	setl	%r15b
               	movzbq	%r15b, %r15
               	cmpl	%esi, %edx
               	setl	%dl
               	movzbq	%dl, %rdx
               	addl	%r15d, %edx
               	cmpl	%edi, %esi
               	setl	%sil
               	movzbq	%sil, %rsi
               	addl	%esi, %edx
               	cmpl	%r8d, %edi
               	setl	%sil
               	movzbq	%sil, %rsi
               	addl	%esi, %edx
               	cmpl	%r13d, %r8d
               	setl	%sil
               	movzbq	%sil, %rsi
               	addl	%esi, %edx
               	cmpl	%ecx, %r9d
               	setg	%sil
               	movzbq	%sil, %rsi
               	addl	%esi, %edx
               	movq	-0x30(%rbp), %r10
               	cmpl	%r10d, %ecx
               	setg	%cl
               	movzbq	%cl, %rcx
               	addl	%edx, %ecx
               	cmpl	%ebx, %r11d
               	setne	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	cmpl	%r14d, %ebx
               	setne	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	cmpl	%r11d, %r14d
               	setne	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	addl	%r12d, %ecx
               	movzbq	(%rax), %rdx
               	movzbq	0xffff(%rax), %rsi
               	addl	%edx, %esi
               	movzbq	0x2(%rax), %rdx
               	movzbq	0x3(%rax), %rax
               	addl	%eax, %edx
               	cmpl	$0xe0, %ecx
               	jne	<addr>
               	cmpl	$0x8, %esi
               	jne	<addr>
               	cmpl	$0x7, %edx
               	jne	<addr>
               	movl	$0x2a, %eax
               	leaq	-0x70(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>
