
sse42_crc32_accumulates_castagnoli.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	pushq	%rbx
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	leaq	-0x10(%rbp), %rdx
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rdx)
               	leaq	-0x8(%rbp), %rdx
               	movq	(%rcx), %r10
               	movq	%r10, (%rdx)
               	movq	%rax, %rcx
               	movl	$0x31, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x32, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x33, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x34, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x35, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x36, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x37, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x38, %r10d
               	crc32b	%r10b, %ecx
               	movl	%ecx, %ecx
               	movl	$0x39, %r10d
               	crc32b	%r10b, %ecx
               	movzwq	-0x10(%rbp), %rdx
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	crc32w	%dx, %esi
               	movzwq	-0xe(%rbp), %rdx
               	movl	%esi, %esi
               	crc32w	%dx, %esi
               	movzwq	-0xc(%rbp), %rdx
               	movl	%esi, %esi
               	crc32w	%dx, %esi
               	movzwq	-0xa(%rbp), %rdx
               	movl	%esi, %esi
               	crc32w	%dx, %esi
               	movl	-0x8(%rbp), %edx
               	movl	$0xffffffff, %edi       # imm = 0xFFFFFFFF
               	crc32l	%edx, %edi
               	movl	-0x4(%rbp), %edx
               	movl	%edi, %edi
               	crc32l	%edx, %edi
               	movq	%rax, %rdx
               	movabsq	$0x3837363534333231, %r10 # imm = 0x3837363534333231
               	crc32q	%r10, %rdx
               	movl	%esi, %eax
               	movl	$0x39, %r10d
               	crc32b	%r10b, %eax
               	movl	%edi, %esi
               	movl	$0x39, %r10d
               	crc32b	%r10b, %esi
               	movl	%edx, %edx
               	movl	$0x39, %r10d
               	crc32b	%r10b, %edx
               	xorq	$-0x1, %rcx
               	cmpl	$0xe3069283, %ecx       # imm = 0xE3069283
               	jne	<addr>
               	xorq	$-0x1, %rax
               	cmpl	$0xe3069283, %eax       # imm = 0xE3069283
               	jne	<addr>
               	xorq	$-0x1, %rsi
               	cmpl	$0xe3069283, %esi       # imm = 0xE3069283
               	je	<addr>
               	movl	$0x2f, %eax
               	popq	%rbx
               	leave
               	retq
               	movq	%rdx, %rax
               	xorq	$-0x1, %rax
               	cmpl	$0xe3069283, %eax       # imm = 0xE3069283
               	je	<addr>
               	movl	$0x30, %eax
               	popq	%rbx
               	leave
               	retq
               	movabsq	$-0x61c8864680b583eb, %rsi # imm = 0x9E3779B97F4A7C15
               	xorl	%r9d, %r9d
               	movq	%r9, %rax
               	movabsq	$0x5851f42d4c957f2d, %rcx # imm = 0x5851F42D4C957F2D
               	imulq	%rsi, %rcx
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rcx, %rsi
               	movq	%rax, %rbx
               	crc32q	%rsi, %rbx
               	xorl	%ecx, %ecx
               	movq	%rax, %r8
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %rsi, %rdx
               	andq	$0xff, %rdx
               	xorq	%r8, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %r8
               	shrq	%r8
               	andq	$0x1, %rdi
               	movq	%rdi, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %r8
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	nopw	(%rax,%rax)
               	cmpq	%r8, %rbx
               	jne	<addr>
               	movl	%esi, %ecx
               	movq	%rax, %rbx
               	crc32l	%ecx, %ebx
               	xorl	%ecx, %ecx
               	movq	%rax, %r8
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %rsi, %rdx
               	andq	$0xff, %rdx
               	xorq	%r8, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %r8
               	shrq	%r8
               	andq	$0x1, %rdi
               	movq	%rdi, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %r8
               	incq	%rcx
               	nopl	(%rax)
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	cmpl	%r8d, %ebx
               	jne	<addr>
               	movq	%rsi, %rcx
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	movq	%rax, %rbx
               	crc32w	%cx, %ebx
               	xorl	%ecx, %ecx
               	movq	%rax, %r8
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %rsi, %rdx
               	andq	$0xff, %rdx
               	xorq	%r8, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdi
               	negq	%rdi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rdx
               	movq	%rdx, %rdi
               	shrq	%rdi
               	andq	$0x1, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %rdi
               	movq	%rdi, %r8
               	shrq	%r8
               	andq	$0x1, %rdi
               	movq	%rdi, %rdx
               	negq	%rdx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdx
               	xorq	%rdx, %r8
               	incq	%rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %ebx
               	jne	<addr>
               	movq	%rsi, %rcx
               	andq	$0xff, %rcx
               	movq	%rax, %r8
               	crc32b	%cl, %r8d
               	movq	%rsi, %rdi
               	andq	$0xff, %rdi
               	xorl	%ecx, %ecx
               	movq	%rax, %rcx
               	xorq	%rdi, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	andq	$0x1, %rcx
               	negq	%rcx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	%rcx
               	andq	$0x1, %rax
               	negq	%rax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	andq	$0x1, %rcx
               	negq	%rcx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	%rcx
               	andq	$0x1, %rax
               	negq	%rax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	andq	$0x1, %rcx
               	negq	%rcx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	%rcx
               	andq	$0x1, %rax
               	negq	%rax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	%rdx
               	andq	$0x1, %rcx
               	movq	%rcx, %rax
               	negq	%rax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rdx
               	movq	%rdx, %rax
               	shrq	%rax
               	andq	$0x1, %rdx
               	movq	%rdx, %rcx
               	negq	%rcx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rax
               	movl	$0x1, %ecx
               	cmpl	$0x1, %ecx
               	jl	<addr>
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movq	%rsi, %rax
               	shrq	$0x20, %rax
               	incq	%r9
               	nopl	(%rax)
               	cmpl	$0xc8, %r9d
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	leave
               	retq
               	movl	$0x38, %eax
               	popq	%rbx
               	leave
               	retq
               	movl	$0x37, %eax
               	popq	%rbx
               	leave
               	retq
               	movl	$0x36, %eax
               	popq	%rbx
               	leave
               	retq
               	movl	$0x35, %eax
               	popq	%rbx
               	leave
               	retq
