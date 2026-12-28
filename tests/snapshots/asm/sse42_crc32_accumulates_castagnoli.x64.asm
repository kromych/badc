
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
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	leaq	0x10(%rsp), %rdx
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rdx)
               	leaq	0x18(%rsp), %rdx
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
               	movzwq	0x10(%rsp), %rdx
               	movq	%rax, %rsi
               	crc32w	%dx, %esi
               	movzwq	0x12(%rsp), %rdx
               	movl	%esi, %esi
               	crc32w	%dx, %esi
               	movzwq	0x14(%rsp), %rdx
               	movl	%esi, %esi
               	crc32w	%dx, %esi
               	movzwq	0x16(%rsp), %rdx
               	movl	%esi, %esi
               	crc32w	%dx, %esi
               	movl	0x18(%rsp), %edx
               	movl	$0xffffffff, %edi       # imm = 0xFFFFFFFF
               	crc32l	%edx, %edi
               	movl	0x1c(%rsp), %edx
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
               	notl	%ecx
               	cmpl	$0xe3069283, %ecx       # imm = 0xE3069283
               	jne	<addr>
               	notl	%eax
               	cmpl	$0xe3069283, %eax       # imm = 0xE3069283
               	jne	<addr>
               	notl	%esi
               	cmpl	$0xe3069283, %esi       # imm = 0xE3069283
               	je	<addr>
               	movl	$0x2f, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movl	%edx, %eax
               	notl	%eax
               	cmpl	$0xe3069283, %eax       # imm = 0xE3069283
               	je	<addr>
               	movl	$0x30, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movabsq	$-0x61c8864680b583eb, %rdx # imm = 0x9E3779B97F4A7C15
               	xorl	%r9d, %r9d
               	movq	%r9, %rdi
               	movabsq	$0x5851f42d4c957f2d, %rax # imm = 0x5851F42D4C957F2D
               	imulq	%rdx, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdi, %rbx
               	crc32q	%rdx, %rbx
               	xorl	%eax, %eax
               	movq	%rdi, %r8
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0xff, %rcx
               	xorq	%r8, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %r8
               	shrq	%r8
               	andl	$0x1, %esi
               	movl	%esi, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %r8
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	cmpq	%r8, %rbx
               	jne	<addr>
               	movl	%edx, %eax
               	movq	%rdi, %rbx
               	crc32l	%eax, %ebx
               	xorl	%eax, %eax
               	movq	%rdi, %r8
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0xff, %rcx
               	xorq	%r8, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %r8
               	shrq	%r8
               	andl	$0x1, %esi
               	movl	%esi, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %r8
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	%r8d, %ebx
               	jne	<addr>
               	movq	%rdx, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movq	%rdi, %rbx
               	crc32w	%ax, %ebx
               	xorl	%eax, %eax
               	movq	%rdi, %r8
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0xff, %rcx
               	xorq	%r8, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %rcx
               	shrq	%rcx
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	%rsi
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rsi
               	movq	%rsi, %r8
               	shrq	%r8
               	andl	$0x1, %esi
               	movl	%esi, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %r8
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	nopl	(%rax)
               	cmpl	%r8d, %ebx
               	jne	<addr>
               	movq	%rdx, %rax
               	andq	$0xff, %rax
               	movq	%rdi, %rsi
               	crc32b	%al, %esi
               	xorq	%rdi, %rax
               	movq	%rax, %rcx
               	shrq	%rcx
               	andl	$0x1, %eax
               	negl	%eax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	%rcx
               	andl	$0x1, %eax
               	negl	%eax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	%rcx
               	andl	$0x1, %eax
               	negl	%eax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	andl	$0x1, %ecx
               	negl	%ecx
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	%rcx
               	andl	$0x1, %eax
               	negl	%eax
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rax
               	xorq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	andl	$0x1, %ecx
               	negl	%ecx
               	andl	$0x82f63b78, %ecx       # imm = 0x82F63B78
               	xorl	%ecx, %eax
               	cmpl	%eax, %esi
               	jne	<addr>
               	movq	%rdx, %rdi
               	shrq	$0x20, %rdi
               	incl	%r9d
               	cmpl	$0xc8, %r9d
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movl	$0x38, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movl	$0x37, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movl	$0x36, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movl	$0x35, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
