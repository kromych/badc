
arm_acle_crc32_and_sha.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	xorl	%eax, %eax
               	imulq	$0x25, %rax, %rcx
               	addq	$0xb, %rcx
               	andq	$0xff, %rcx
               	movb	%cl, (%rsp,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x3d, %eax
               	jl	<addr>
               	leaq	<rip>, %r8
               	movl	$0xffffffff, %edx       # imm = 0xFFFFFFFF
               	movl	$0xedb88320, %eax       # imm = 0xEDB88320
               	xorl	%ecx, %ecx
               	movzbq	(%r8,%rcx), %rsi
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	movq	%rdx, %rsi
               	shrq	%rsi
               	andq	$0x1, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	movq	%rdx, %rsi
               	shrq	%rsi
               	andq	$0x1, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	movq	%rdx, %rsi
               	shrq	%rsi
               	andq	$0x1, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andq	$0x1, %rsi
               	movq	%rsi, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	movq	%rdi, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	incq	%rcx
               	cmpl	$0x9, %ecx
               	jl	<addr>
               	cmpl	$0x340bc6d9, %edx       # imm = 0x340BC6D9
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	<rip>, %r8
               	movl	$0xffffffff, %edx       # imm = 0xFFFFFFFF
               	movl	$0x82f63b78, %eax       # imm = 0x82F63B78
               	xorl	%ecx, %ecx
               	movzbq	(%r8,%rcx), %rsi
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	movq	%rdx, %rsi
               	shrq	%rsi
               	andq	$0x1, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	movq	%rdx, %rsi
               	shrq	%rsi
               	andq	$0x1, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	movq	%rdx, %rsi
               	shrq	%rsi
               	andq	$0x1, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andq	$0x1, %rsi
               	movq	%rsi, %rdx
               	negq	%rdx
               	andq	%rax, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	movq	%rdi, %rsi
               	negq	%rsi
               	andq	%rax, %rsi
               	xorq	%rsi, %rdx
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x9, %ecx
               	jl	<addr>
               	cmpl	$0x1cf96d7c, %edx       # imm = 0x1CF96D7C
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x48, %rsp
               	retq
