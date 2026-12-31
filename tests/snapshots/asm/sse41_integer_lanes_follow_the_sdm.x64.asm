
sse41_integer_lanes_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_products_packs>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0x3(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x18, %rax
               	movabsq	$-0xff000001, %rdx      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rcx, %rdx
               	shlq	$0x18, %rax
               	orq	%rax, %rdx
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0x7(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rsi), %r8
               	orq	%r8, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rsi), %r8
               	orq	%r8, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rsi), %r8
               	orq	%r8, %rcx
               	imulq	%rcx, %rax
               	movabsq	$-0xff00000001, %rcx    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x18, %rax
               	movabsq	$0xffffffffffffff, %rbx # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %rbx
               	shlq	$0x38, %rax
               	orq	%rax, %rbx
               	movzbq	0xb(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0xb(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x18, %rax
               	movabsq	$-0xff000001, %rdx      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rcx, %rdx
               	shlq	$0x18, %rax
               	orq	%rax, %rdx
               	movzbq	0xf(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0xf(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rsi), %r8
               	orq	%r8, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rsi), %r8
               	orq	%r8, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rsi), %r8
               	orq	%r8, %rcx
               	imulq	%rcx, %rax
               	movabsq	$-0xff00000001, %rcx    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x18, %rax
               	movabsq	$0xffffffffffffff, %rbp # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %rbp
               	shlq	$0x38, %rax
               	orq	%rax, %rbp
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0x3(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r8      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r8
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %r14 # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r14
               	shlq	$0x38, %rax
               	orq	%rax, %r14
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0x7(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x3(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	$-0x1, %rdx
               	xorl	%r8d, %r8d
               	cmpq	%rcx, %rax
               	movq	%r8, %rax
               	cmovgq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %r13 # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r13
               	shlq	$0x38, %rax
               	orq	%rax, %r13
               	movzbq	0xb(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0xb(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r8      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r8
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %r15 # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r15
               	shlq	$0x38, %rax
               	orq	%rax, %r15
               	movzbq	0xf(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xb(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0xf(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xb(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	$-0x1, %rdx
               	xorl	%r8d, %r8d
               	cmpq	%rcx, %rax
               	movq	%r8, %rax
               	cmovgq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %r12 # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r12
               	shlq	$0x38, %rax
               	orq	%rax, %r12
               	xorl	%r9d, %r9d
               	movabsq	$-0x100000000, %r10     # imm = 0xFFFFFFFF00000000
               	movq	%r9, %rcx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	shlq	%rdx
               	movb	%al, 0x30(%rsp,%rdx)
               	shrq	$0x8, %rax
               	movb	%al, 0x31(%rsp,%rdx)
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	cmpl	$0x4, %ecx
               	movq	%rsi, %r8
               	cmovlq	%rdi, %r8
               	movq	%rcx, %rdx
               	andq	$0x3, %rdx
               	shlq	$0x2, %rdx
               	movzbq	0x3(%r8,%rdx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rdx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rdx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rdx), %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1f, %rdx
               	movq	%rax, %r8
               	orq	%r10, %r8
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%r9, %rax
               	jmp	<addr>
               	movl	$0xffff, %edx           # imm = 0xFFFF
               	cmpq	$0xffff, %rax           # imm = 0xFFFF
               	cmovgq	%rdx, %rax
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpmulld	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rax
               	xorq	%rbx, %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	%rbp, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpmuldq	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rax
               	xorq	%r14, %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	%r15, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpackusdw	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rax
               	xorq	0x30(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpcmpgtq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%r13, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	%r12, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %eax
               	jmp	<addr>

<check_blends>:
               	subq	$0x18, %rsp
               	xorl	%r11d, %r11d
               	movq	%r11, %rax
               	xorl	%ecx, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, (%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x1(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpblendw	$0x0, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3,4,5,6,7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movl	$0xff, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, (%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x1(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpblendw	$0xff, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0,1,2,3,4,5,6,7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movl	$0xa5, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, (%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x1(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpblendw	$0xa5, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0],xmm0[1],xmm1[2],xmm0[3,4],xmm1[5],xmm0[6],xmm1[7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movl	$0x3c, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, (%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x1(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpblendw	$0x3c, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[2,3,4,5],xmm0[6,7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movl	$0x81, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, (%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x1(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpblendw	$0x81, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0],xmm0[1,2,3,4,5,6],xmm1[7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	movq	%r11, %r9
               	cmovneq	%rcx, %r9
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, (%rdx,%rax)
               	je	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	jmp	<addr>
               	movzbq	(%rdi,%rax), %rcx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	movups	(%rdx), %xmm2
               	vpblendvb	%xmm2, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	movq	%r9, %rax
               	cmovneq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<check_elements>:
               	movzbq	0x3(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rsi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movslq	%eax, %rdx
               	movzbq	0xf(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xb(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rsi), %rcx
               	orq	%rcx, %rax
               	xorl	%esi, %esi
               	movups	(%rdi), %xmm0
               	pextrb	$0x0, %xmm0, %ecx
               	movzbq	(%rdi), %r8
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	movups	(%rdi), %xmm0
               	pextrb	$0x9, %xmm0, %ecx
               	movzbq	0x9(%rdi), %r8
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	pextrb	$0xf, %xmm0, %ecx
               	movzbq	0xf(%rdi), %r8
               	cmpl	%r8d, %ecx
               	je	<addr>
               	movl	$0x10, %esi
               	movups	(%rdi), %xmm0
               	pextrd	$0x3, %xmm0, %r8d
               	movzbq	0xf(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi), %r9
               	orq	%r9, %rcx
               	movq	%rcx, %r9
               	shrq	$0x1f, %r9
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	movups	(%rdi), %xmm0
               	pextrq	$0x0, %xmm0, %r8
               	movzbq	0x7(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x3(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rdi), %r9
               	orq	%r9, %rcx
               	cmpq	%rcx, %r8
               	jne	<addr>
               	pextrq	$0x1, %xmm0, %r8
               	movzbq	0xf(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xb(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rdi), %r9
               	orq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi), %r9
               	orq	%r9, %rcx
               	cmpq	%rcx, %r8
               	je	<addr>
               	movl	$0x10, %esi
               	movq	(%rdi), %r10
               	movq	0x8(%rdi), %rcx
               	movabsq	$-0xff000001, %r9       # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rcx, %r9
               	movq	%rdx, %r8
               	andq	$0xff, %r8
               	movq	%r8, %rcx
               	shlq	$0x18, %rcx
               	orq	%rcx, %r9
               	movups	(%rdi), %xmm0
               	movapd	%xmm0, %xmm1
               	pinsrb	$0xb, %edx, %xmm1
               	vmovq	%xmm1, %rcx
               	xorq	%r10, %rcx
               	vpextrq	$0x1, %xmm1, %r10
               	xorq	%r9, %r10
               	orq	%r10, %rcx
               	movl	$0x10, %r9d
               	testq	%rcx, %rcx
               	cmoveq	%rsi, %r9
               	movq	(%rdi), %r10
               	movq	0x8(%rdi), %rcx
               	andq	$-0x100, %rcx
               	orq	%r8, %rcx
               	movq	%rdx, %rsi
               	shrq	$0x8, %rsi
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	andq	$0xff, %rsi
               	shlq	$0x8, %rsi
               	orq	%rsi, %rcx
               	movq	%rdx, %rsi
               	shrq	$0x10, %rsi
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	andq	$0xff, %rsi
               	shlq	$0x10, %rsi
               	orq	%rsi, %rcx
               	movq	%rdx, %rsi
               	shrq	$0x18, %rsi
               	movabsq	$-0xff000001, %r8       # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rcx, %r8
               	andq	$0xff, %rsi
               	shlq	$0x18, %rsi
               	orq	%rsi, %r8
               	movapd	%xmm0, %xmm1
               	pinsrd	$0x2, %edx, %xmm1
               	vmovq	%xmm1, %rcx
               	xorq	%r10, %rcx
               	vpextrq	$0x1, %xmm1, %rdx
               	xorq	%r8, %rdx
               	orq	%rdx, %rcx
               	movl	$0x10, %edx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %r9
               	movq	(%rdi), %rsi
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x38, %rdx
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x38, %rdx
               	orq	%rdx, %rcx
               	pinsrq	$0x1, %rax, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%rsi, %rax
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	%rcx, %rdx
               	orq	%rdx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	movq	%r9, %rax
               	cmovneq	%rcx, %rax
               	retq

<check_ptest>:
               	subq	$0x38, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	leaq	0x18(%rsp), %rcx
               	movzbq	(%rbp), %rax
               	movzbq	(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x18(%rsp)
               	movzbq	0x1(%rbp), %rax
               	movzbq	0x1(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x19(%rsp)
               	movzbq	0x2(%rbp), %rax
               	movzbq	0x2(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1a(%rsp)
               	movzbq	0x3(%rbp), %rax
               	movzbq	0x3(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1b(%rsp)
               	movzbq	0x4(%rbp), %rax
               	movzbq	0x4(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1c(%rsp)
               	movzbq	0x5(%rbp), %rax
               	movzbq	0x5(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1d(%rsp)
               	movzbq	0x6(%rbp), %rax
               	movzbq	0x6(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1e(%rsp)
               	movzbq	0x7(%rbp), %rax
               	movzbq	0x7(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1f(%rsp)
               	movzbq	0x8(%rbp), %rax
               	movzbq	0x8(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x20(%rsp)
               	movzbq	0x9(%rbp), %rax
               	movzbq	0x9(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x21(%rsp)
               	movzbq	0xa(%rbp), %rax
               	movzbq	0xa(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x22(%rsp)
               	movzbq	0xb(%rbp), %rax
               	movzbq	0xb(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x23(%rsp)
               	movzbq	0xc(%rbp), %rax
               	movzbq	0xc(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x24(%rsp)
               	movzbq	0xd(%rbp), %rax
               	movzbq	0xd(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x25(%rsp)
               	movzbq	0xe(%rbp), %rax
               	movzbq	0xe(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x26(%rsp)
               	movzbq	0xf(%rbp), %rax
               	movzbq	0xf(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x27(%rsp)
               	xorl	%edi, %edi
               	movq	%rbp, 0x28(%rsp)
               	movq	%rsi, 0x30(%rsp)
               	movq	%rcx, 0x38(%rsp)
               	vpcmpeqd	%xmm3, %xmm3, %xmm3
               	movq	%rdi, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jge	<addr>
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	movq	%rdx, %r8
               	movq	0x28(%rsp,%rdi,8), %r9
               	movzbq	(%r9,%rcx), %r11
               	movq	0x28(%rsp,%rax,8), %r10
               	movzbq	(%r10,%rcx), %rsi
               	andl	%esi, %r11d
               	testl	%r11d, %r11d
               	sete	%sil
               	movzbq	%sil, %rsi
               	andl	%esi, %r8d
               	movzbq	(%r9,%rcx), %rsi
               	movzbq	(%r10,%rcx), %r9
               	andnl	%r9d, %esi, %esi
               	testl	%esi, %esi
               	sete	%sil
               	movzbq	%sil, %rsi
               	andl	%esi, %edx
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movq	0x28(%rsp,%rdi,8), %rsi
               	movups	(%rsi), %xmm0
               	movq	0x28(%rsp,%rax,8), %rcx
               	movups	(%rcx), %xmm1
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	vpxor	%xmm3, %xmm0, %xmm2
               	vpand	%xmm1, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	xorl	%esi, %esi
               	testq	%rcx, %rcx
               	je	<addr>
               	vpxor	%xmm3, %xmm0, %xmm2
               	vpand	%xmm1, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %r9
               	orq	%r9, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%edx, %edx
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testl	%r8d, %r8d
               	cmovneq	%rsi, %r9
               	cmpl	%r9d, %ecx
               	jne	<addr>
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	xorl	%esi, %esi
               	testq	%rcx, %rcx
               	je	<addr>
               	vpxor	%xmm3, %xmm0, %xmm0
               	vpand	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vpextrq	$0x1, %xmm0, %r9
               	orq	%r9, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%r8d, %r8d
               	cmovneq	%rsi, %rdx
               	cmpl	%edx, %ecx
               	je	<addr>
               	movl	$0x20, %ebx
               	jmp	<addr>
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movq	%rsi, %rcx
               	jmp	<addr>
               	incq	%rdi
               	cmpl	$0x3, %edi
               	jl	<addr>
               	cmpb	$-0x1, (%rbp)
               	sete	%al
               	movzbq	%al, %rax
               	cmpb	$-0x1, 0x1(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x2(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x3(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x4(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x5(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x6(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x7(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x8(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x9(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xa(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xb(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xc(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xd(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xe(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xf(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	movups	(%rbp), %xmm0
               	vpcmpeqd	%xmm0, %xmm0, %xmm2
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	vpand	%xmm2, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpxor	%xmm1, %xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x20, %ebx
               	movq	%rbx, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x38, %rsp
               	retq

<check_mpsadbw>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	xorl	%r8d, %r8d
               	movq	%r8, %rax
               	movzbq	(%rdi,%rax), %rcx
               	movzbq	(%rsi), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	leaq	0x1(%rax), %r9
               	movzbq	0x1(%rdi,%rax), %rcx
               	movzbq	0x1(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x2(%rdi,%rax), %rcx
               	movzbq	0x2(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x3(%rdi,%rax), %rcx
               	movzbq	0x3(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rdx, %rcx
               	shlq	%rax
               	movb	%cl, 0x10(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%rax)
               	movq	%r9, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x0, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	movq	%r8, %rbx
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	movzbq	(%rdi,%rax), %rcx
               	movzbq	0x4(%rsi), %r8
               	subq	%r8, %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %r8
               	leaq	0x1(%rax), %r9
               	movzbq	0x1(%rdi,%rax), %rcx
               	movzbq	0x5(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %r8
               	movzbq	0x2(%rdi,%rax), %rcx
               	movzbq	0x6(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %r8
               	movzbq	0x3(%rdi,%rax), %rcx
               	movzbq	0x7(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%r8, %rcx
               	shlq	%rax
               	movb	%cl, 0x10(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%rax)
               	movq	%r9, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x1, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	movzbq	(%rdi,%rax), %rcx
               	movzbq	0x8(%rsi), %r8
               	subq	%r8, %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %r8
               	leaq	0x1(%rax), %r9
               	movzbq	0x1(%rdi,%rax), %rcx
               	movzbq	0x9(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %r8
               	movzbq	0x2(%rdi,%rax), %rcx
               	movzbq	0xa(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %r8
               	movzbq	0x3(%rdi,%rax), %rcx
               	movzbq	0xb(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%r8, %rcx
               	shlq	%rax
               	movb	%cl, 0x10(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%rax)
               	movq	%r9, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x2, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	xorl	%eax, %eax
               	movzbq	(%rdi,%rax), %rcx
               	movzbq	0xc(%rsi), %r8
               	subq	%r8, %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %r8
               	leaq	0x1(%rax), %r9
               	movzbq	0x1(%rdi,%rax), %rcx
               	movzbq	0xd(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %r8
               	movzbq	0x2(%rdi,%rax), %rcx
               	movzbq	0xe(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%rcx, %r8
               	movzbq	0x3(%rdi,%rax), %rcx
               	movzbq	0xf(%rsi), %r10
               	subq	%r10, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	testl	%ecx, %ecx
               	cmovlq	%r10, %rcx
               	addq	%r8, %rcx
               	shlq	%rax
               	movb	%cl, 0x10(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%rax)
               	movq	%r9, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x3, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%cs:0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	%cs:0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	movq	%rbx, %r11
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movzbq	0x4(%rdi,%rax), %rcx
               	movzbq	(%rsi), %r8
               	subq	%r8, %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %r8
               	movzbq	0x5(%rdi,%rax), %rcx
               	movzbq	0x1(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x6(%rdi,%rax), %rcx
               	movzbq	0x2(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x7(%rdi,%rax), %rcx
               	movzbq	0x3(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%r8, %rcx
               	movq	%rax, %r8
               	shlq	%r8
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x4, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movzbq	0x4(%rdi,%rax), %rcx
               	movzbq	0x4(%rsi), %r8
               	subq	%r8, %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %r8
               	movzbq	0x5(%rdi,%rax), %rcx
               	movzbq	0x5(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x6(%rdi,%rax), %rcx
               	movzbq	0x6(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x7(%rdi,%rax), %rcx
               	movzbq	0x7(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%r8, %rcx
               	movq	%rax, %r8
               	shlq	%r8
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x5, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movzbq	0x4(%rdi,%rax), %rcx
               	movzbq	0x8(%rsi), %r8
               	subq	%r8, %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %r8
               	movzbq	0x5(%rdi,%rax), %rcx
               	movzbq	0x9(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x6(%rdi,%rax), %rcx
               	movzbq	0xa(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x7(%rdi,%rax), %rcx
               	movzbq	0xb(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%r8, %rcx
               	movq	%rax, %r8
               	shlq	%r8
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x6, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r11
               	xorl	%eax, %eax
               	movzbq	0x4(%rdi,%rax), %rcx
               	movzbq	0xc(%rsi), %r8
               	subq	%r8, %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %r8
               	movzbq	0x5(%rdi,%rax), %rcx
               	movzbq	0xd(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x6(%rdi,%rax), %rcx
               	movzbq	0xe(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%rcx, %r8
               	movzbq	0x7(%rdi,%rax), %rcx
               	movzbq	0xf(%rsi), %r9
               	subq	%r9, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	testl	%ecx, %ecx
               	cmovlq	%r9, %rcx
               	addq	%r8, %rcx
               	movq	%rax, %r8
               	shlq	%r8
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vmpsadbw	$0x7, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	movq	%r11, %rdx
               	cmovneq	%rcx, %rdx
               	leaq	<rip>, %rax # <addr>
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rax)
               	movups	(%rax), %xmm0
               	vmovq	%xmm0, %rax
               	movq	(%rdi), %rcx
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	movq	0x8(%rdi), %rsi
               	xorq	%rsi, %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq

<main>:
               	subq	$0x1a8, %rsp            # imm = 0x1A8
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x178(%rsp)
               	movq	0x178(%rsp), %r12
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x180(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x190(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x1a0(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	jmp	<addr>
               	movq	0x178(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x190(%rsp), %rax
               	leaq	0x180(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x180(%rsp), %xmm0
               	movups	0x190(%rsp), %xmm1
               	vpminsb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x30(%rsp)
               	vpmaxsb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x40(%rsp)
               	vpminuw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x50(%rsp)
               	vpmaxuw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x60(%rsp)
               	vpminsd	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x70(%rsp)
               	vpmaxsd	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x80(%rsp)
               	vpminud	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x90(%rsp)
               	vpmaxud	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xa0(%rsp)
               	xorl	%r13d, %r13d
               	leaq	<rip>, %rcx # <addr>
               	movq	%r13, %rax
               	shrq	%rax
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	xorl	%ebp, %ebp
               	movl	(%rax), %edi
               	movslq	0x4(%rax), %r14
               	leal	-0x1(%rdi), %esi
               	movq	%r13, %r15
               	andq	$0x1, %r15
               	movl	$0x10, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %ebp
               	jge	<addr>
               	xorl	%eax, %eax
               	movl	%edi, %edx
               	imull	%ebp, %edx
               	movq	%rsi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %r10d
               	movslq	%r10d, %r10
               	movzbq	0x180(%rsp,%r10), %r10
               	orq	%r10, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x8, %edi
               	jge	<addr>
               	movl	%edi, %edx
               	shll	$0x3, %edx
               	leal	-0x1(%rdx), %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	movslq	%edx, %rdx
               	shlxq	%rdx, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	%edi, %r10d
               	imull	%ebp, %r10d
               	movq	%rsi, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r10,%rdx), %r11d
               	movslq	%r11d, %r11
               	movzbq	0x190(%rsp,%r11), %r11
               	orq	%r11, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	nop
               	cmpl	$0x8, %edi
               	jge	<addr>
               	movl	%edi, %r10d
               	shll	$0x3, %r10d
               	leal	-0x1(%r10), %edx
               	movslq	%edx, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rdx
               	movslq	%r10d, %r10
               	shlxq	%r10, %rdx, %rdx
               	orq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rcx, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	testq	%r14, %r14
               	cmoveq	%rdx, %r10
               	testq	%r15, %r15
               	je	<addr>
               	xorl	%edx, %edx
               	cmpq	%rcx, %rax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	testl	%r10d, %r10d
               	movq	%r11, %r10
               	cmovneq	%rdx, %r10
               	testq	%r10, %r10
               	cmovneq	%rax, %rcx
               	movl	%edi, %r10d
               	imull	%ebp, %r10d
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leal	(%r10,%rax), %r11d
               	movslq	%r11d, %r11
               	movl	%eax, %ebx
               	shll	$0x3, %ebx
               	movslq	%ebx, %rbx
               	shrxq	%rbx, %rcx, %rbx
               	movb	%bl, 0x1b0(%rsp,%r11)
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	incl	%ebp
               	movl	$0x10, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %ebp
               	jl	<addr>
               	leaq	%cs:0x30(%rsp), %rax
               	movq	%r13, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x1b0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x1b8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r13
               	cmpl	$0x8, %r13d
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	%r12d, %ebx
               	orl	%eax, %ebx
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	movl	%ebx, %r10d
               	orl	%eax, %r10d
               	movq	%r10, 0x170(%rsp)
               	movups	0x180(%rsp), %xmm0
               	pmovsxbw	%xmm0, %xmm1
               	movups	%xmm1, 0xb0(%rsp)
               	pmovsxbd	%xmm0, %xmm1
               	movups	%xmm1, 0xc0(%rsp)
               	pmovsxbq	%xmm0, %xmm1
               	movups	%xmm1, 0xd0(%rsp)
               	pmovsxwd	%xmm0, %xmm1
               	movups	%xmm1, 0xe0(%rsp)
               	pmovsxwq	%xmm0, %xmm1
               	movups	%xmm1, 0xf0(%rsp)
               	pmovsxdq	%xmm0, %xmm1
               	movups	%xmm1, 0x100(%rsp)
               	pmovzxbw	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero,xmm0[4],zero,xmm0[5],zero,xmm0[6],zero,xmm0[7],zero
               	movups	%xmm1, 0x110(%rsp)
               	pmovzxbd	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero,xmm0[2],zero,zero,zero,xmm0[3],zero,zero,zero
               	movups	%xmm1, 0x120(%rsp)
               	pmovzxbq	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,zero,zero,zero,zero,zero,zero,xmm0[1],zero,zero,zero,zero,zero,zero,zero
               	movups	%xmm1, 0x130(%rsp)
               	pmovzxwd	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero
               	movups	%xmm1, 0x140(%rsp)
               	pmovzxwq	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero
               	movups	%xmm1, 0x150(%rsp)
               	pmovzxdq	%xmm0, %xmm0            # xmm0 = xmm0[0],zero,xmm0[1],zero
               	movups	%xmm0, 0x160(%rsp)
               	xorl	%r15d, %r15d
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x2aaaaaab, %r15, %rax # imm = 0x2AAAAAAB
               	shrq	$0x20, %rax
               	imulq	$0x6, %rax, %rdx
               	movq	%r15, %rax
               	subq	%rdx, %rax
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	xorl	%ebx, %ebx
               	movl	(%rax), %ebp
               	movl	0x4(%rax), %esi
               	leal	-0x1(%rbp), %r8d
               	movl	%ebp, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r13
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r12
               	cmpl	$0x6, %r15d
               	setl	%r14b
               	movzbq	%r14b, %r14
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ebx
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	%ebp, %r9d
               	imull	%ebx, %r9d
               	movq	%r8, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r9,%rax), %r10d
               	movslq	%r10d, %r10
               	movzbq	0x180(%rsp,%r10), %r10
               	orq	%r10, %rcx
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	nopl	(%rax)
               	cmpl	$0x8, %ebp
               	jge	<addr>
               	shrxq	%r13, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	%r12, %rcx
               	movl	%esi, %r9d
               	imull	%ebx, %r9d
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	%cs:(%r9,%rax), %r10d
               	movslq	%r10d, %r10
               	movl	%eax, %r11d
               	shll	$0x3, %r11d
               	movslq	%r11d, %r11
               	shrxq	%r11, %rcx, %r11
               	movb	%r11b, 0x1c0(%rsp,%r10)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	incl	%ebx
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ebx
               	jl	<addr>
               	leaq	0xb0(%rsp), %rax
               	movq	%r15, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x1c0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x1c8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r15
               	cmpl	$0xc, %r15d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	0x170(%rsp), %rbx
               	orl	%eax, %ebx
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	leaq	0x1a0(%rsp), %rdx
               	callq	<addr>
               	orl	%eax, %ebx
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %ebx
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %ebx
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	movq	%rax, %rdi
               	shlq	%rdi
               	movzbq	0x181(%rsp,%rdi), %rsi
               	shll	$0x8, %esi
               	movzbq	0x180(%rsp,%rdi), %rdi
               	orl	%edi, %esi
               	movq	%rcx, %r8
               	shlq	%r8
               	movzbq	0x181(%rsp,%r8), %rdi
               	shll	$0x8, %edi
               	movzbq	0x180(%rsp,%r8), %r8
               	orl	%r8d, %edi
               	cmpl	%edi, %esi
               	cmovbq	%rax, %rcx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movq	%rcx, %rsi
               	shlq	%rsi
               	movzbq	0x181(%rsp,%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x180(%rsp,%rsi), %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	andq	$0xff, %rdx
               	shrq	$0x8, %rax
               	shlq	$0x8, %rax
               	orq	%rax, %rdx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rdx
               	movups	0x180(%rsp), %xmm0
               	phminposuw	%xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%rdx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	$0x40, %edx
               	testq	%rax, %rax
               	cmovneq	%rdx, %rcx
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	orl	%ecx, %ebx
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	movl	%ebx, %r12d
               	orl	%eax, %r12d
               	addq	$0x1, 0x178(%rsp)
               	movq	0x178(%rsp), %rax
               	cmpl	$0x12c, %eax            # imm = 0x12C
               	jl	<addr>
               	movq	%r12, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x1a8, %rsp            # imm = 0x1A8
               	retq
