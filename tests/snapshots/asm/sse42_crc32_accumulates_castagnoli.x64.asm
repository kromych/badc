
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
               	subq	$0x28, %rsp
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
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
               	movq	%rax, %rdx
               	movl	$0x3231, %r10d          # imm = 0x3231
               	crc32w	%r10w, %edx
               	movl	%edx, %edx
               	movl	$0x3433, %r10d          # imm = 0x3433
               	crc32w	%r10w, %edx
               	movl	%edx, %edx
               	movl	$0x3635, %r10d          # imm = 0x3635
               	crc32w	%r10w, %edx
               	movl	%edx, %edx
               	movl	$0x3837, %r10d          # imm = 0x3837
               	crc32w	%r10w, %edx
               	movq	%rax, %rsi
               	movl	$0x34333231, %r10d      # imm = 0x34333231
               	crc32l	%r10d, %esi
               	movl	%esi, %esi
               	movl	$0x38373635, %r10d      # imm = 0x38373635
               	crc32l	%r10d, %esi
               	movq	%rax, %rdi
               	movabsq	$0x3837363534333231, %r10 # imm = 0x3837363534333231
               	crc32q	%r10, %rdi
               	movl	%edx, %eax
               	movl	$0x39, %r10d
               	crc32b	%r10b, %eax
               	movl	%esi, %edx
               	movq	%rdx, %rsi
               	movl	$0x39, %r10d
               	crc32b	%r10b, %esi
               	movl	%edi, %edx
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
               	addq	$0x28, %rsp
               	retq
               	notl	%edx
               	cmpl	$0xe3069283, %edx       # imm = 0xE3069283
               	je	<addr>
               	movl	$0x30, %eax
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x61c8864680b583eb, %rax # imm = 0x9E3779B97F4A7C15
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rcx, %r10
               	crc32q	%rax, %r10
               	movq	%r10, 0x18(%rsp)
               	movq	%rax, %rsi
               	andq	$0xff, %rsi
               	xorq	%rcx, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rax, %rdi
               	shrq	$0x8, %rdi
               	andq	$0xff, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rax, %rdi
               	shrq	$0x10, %rdi
               	andq	$0xff, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rax, %rdi
               	shrq	$0x18, %rdi
               	andq	$0xff, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %r8
               	shrq	%r8
               	andl	$0x1, %edi
               	movl	%edi, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %r8
               	movq	%rax, %r9
               	shrq	$0x20, %r9
               	movq	%r9, %rsi
               	andq	$0xff, %rsi
               	xorq	%r8, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rax, %rdi
               	shrq	$0x28, %rdi
               	andq	$0xff, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rax, %rdi
               	shrq	$0x30, %rdi
               	andq	$0xff, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rax, %rdi
               	shrq	$0x38, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r11d      # imm = 0x82F63B78
               	andq	%r11, %rdi
               	xorq	%rdi, %rsi
               	movq	%r9, 0x10(%rsp)
               	movq	%rsi, %r10
               	movq	0x18(%rsp), %rsi
               	cmpq	%r10, %rsi
               	jne	<addr>
               	movl	%eax, %esi
               	movq	%rcx, %r10
               	crc32l	%esi, %r10d
               	movq	%r10, 0x18(%rsp)
               	movq	%rax, %r10
               	andq	$0xff, %r10
               	movq	%rcx, %rdi
               	xorq	%r10, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r9d       # imm = 0x82F63B78
               	andq	%r9, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r9d       # imm = 0x82F63B78
               	andq	%r9, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r9d       # imm = 0x82F63B78
               	andq	%r9, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r9d       # imm = 0x82F63B78
               	andq	%r9, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r9d       # imm = 0x82F63B78
               	andq	%r9, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r9d       # imm = 0x82F63B78
               	andq	%r9, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r9d       # imm = 0x82F63B78
               	andq	%r9, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %r9
               	shrq	%r9
               	andl	$0x1, %esi
               	negl	%esi
               	movq	%r10, (%rsp)
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rsi
               	xorq	%rsi, %r9
               	movq	%rax, %rsi
               	shrq	$0x8, %rsi
               	andq	$0xff, %rsi
               	xorq	%r9, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rdi
               	xorq	%rdi, %rsi
               	movq	%rsi, %rdi
               	shrq	%rdi
               	andl	$0x1, %esi
               	negl	%esi
               	movl	$0x82f63b78, %r10d      # imm = 0x82F63B78
               	andq	%r10, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rsi
               	shrq	%rsi
               	andl	$0x1, %edi
               	negl	%edi
               	andl	$0x82f63b78, %edi       # imm = 0x82F63B78
               	xorl	%edi, %esi
               	movq	(%rsp), %r10
               	movq	%r10, %rdi
               	movq	%r8, %r10
               	movq	0x18(%rsp), %r8
               	cmpl	%r10d, %r8d
               	jne	<addr>
               	movq	%rax, %r8
               	andq	$0xffff, %r8            # imm = 0xFFFF
               	movq	%r8, %r10
               	movq	%rcx, %r8
               	crc32w	%r10w, %r8d
               	cmpl	%esi, %r8d
               	jne	<addr>
               	crc32b	%dil, %ecx
               	cmpl	%r9d, %ecx
               	jne	<addr>
               	incl	%edx
               	movq	0x10(%rsp), %rcx
               	cmpl	$0xc8, %edx
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x38, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x37, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x36, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x35, %eax
               	addq	$0x28, %rsp
               	retq
