
pragma_pack_bitfield_layout.x64:	file format elf64-x86-64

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
               	subq	$0x38, %rsp
               	xorl	%eax, %eax
               	movl	$0x1, 0x28(%rsp)
               	movzwq	0x29(%rsp), %rcx
               	andl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	orl	$0x7ffe, %ecx           # imm = 0x7FFE
               	movw	%cx, 0x29(%rsp)
               	movw	$0x1234, 0x2b(%rsp)     # imm = 0x1234
               	movl	0x28(%rsp), %edx
               	xorl	$0x347ffe01, %edx       # imm = 0x347FFE01
               	movzbq	0x2c(%rsp), %rsi
               	xorl	$0x12, %esi
               	orl	%esi, %edx
               	testl	%edx, %edx
               	jne	<addr>
               	shlq	$0x31, %rcx
               	sarq	$0x31, %rcx
               	cmpl	$-0x2, %ecx
               	jne	<addr>
               	movw	$0x0, 0x28(%rsp)
               	movq	$0x1, 0x20(%rsp)
               	movq	0x21(%rsp), %rcx
               	movabsq	$-0x1000000000000000, %r11 # imm = 0xF000000000000000
               	andq	%r11, %rcx
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	orq	%r11, %rcx
               	movq	%rcx, 0x21(%rsp)
               	movb	$0x2, 0x29(%rsp)
               	movq	0x20(%rsp), %rdx
               	xorq	$-0xff, %rdx
               	movzwq	0x28(%rsp), %rsi
               	xorq	$0x200, %rsi            # imm = 0x200
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	shlq	$0x4, %rcx
               	sarq	$0x4, %rcx
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x27bdffe23c0079a, %r11 # imm = 0x27BDFFE23C0079A
               	xorq	%r11, %rcx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x1410016a20002, %r11  # imm = 0x1410016A20002
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	<rip>, %ecx # <addr>
               	andl	$0x3fffff, %ecx         # imm = 0x3FFFFF
               	cmpl	$0x79a, %ecx            # imm = 0x79A
               	jne	<addr>
               	movl	<rip>, %ecx # <addr>
               	sarq	$0x6, %rcx
               	shlq	$0x29, %rcx
               	sarq	$0x29, %rcx
               	cmpl	$0xfffff88f, %ecx       # imm = 0xFFFFF88F
               	jne	<addr>
               	movl	<rip>, %ecx # <addr>
               	sarq	$0x5, %rcx
               	andl	$0x3ffffff, %ecx        # imm = 0x3FFFFFF
               	cmpl	$0x13de, %ecx           # imm = 0x13DE
               	jne	<addr>
               	movzwq	<rip>, %rcx # <addr>
               	sarq	$0x7, %rcx
               	shlq	$0x3b, %rcx
               	sarq	$0x3b, %rcx
               	cmpl	$0x4, %ecx
               	jne	<addr>
               	movl	<rip>, %ecx # <addr>
               	sarq	$0x4, %rcx
               	shlq	$0x2c, %rcx
               	sarq	$0x2c, %rcx
               	cmpl	$0x16a, %ecx            # imm = 0x16A
               	jne	<addr>
               	movl	<rip>, %ecx # <addr>
               	sarq	$0x8, %rcx
               	andl	$0xfffff, %ecx          # imm = 0xFFFFF
               	cmpl	$0x141, %ecx            # imm = 0x141
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	$0x0, 0x20(%rsp)
               	movl	$0x0, 0x28(%rsp)
               	movw	$0x0, 0x2c(%rsp)
               	movb	%al, 0x2e(%rsp)
               	movl	0x20(%rsp), %ecx
               	andl	$0xffc00000, %ecx       # imm = 0xFFC00000
               	orl	$0x79a, %ecx            # imm = 0x79A
               	movl	%ecx, 0x20(%rsp)
               	movl	0x22(%rsp), %ecx
               	andl	$0xe000003f, %ecx       # imm = 0xE000003F
               	orl	$0x1ffe23c0, %ecx       # imm = 0x1FFE23C0
               	movl	%ecx, 0x22(%rsp)
               	movl	0x25(%rsp), %ecx
               	andl	$0x8000001f, %ecx       # imm = 0x8000001F
               	orl	$0x27bc0, %ecx          # imm = 0x27BC0
               	movl	%ecx, 0x25(%rsp)
               	movzwq	0x28(%rsp), %rcx
               	andl	$0xfffff07f, %ecx       # imm = 0xFFFFF07F
               	orl	$0x200, %ecx            # imm = 0x200
               	movw	%cx, 0x28(%rsp)
               	movl	0x29(%rsp), %ecx
               	andl	$0xff00000f, %ecx       # imm = 0xFF00000F
               	orl	$0x16a0, %ecx           # imm = 0x16A0
               	movl	%ecx, 0x29(%rsp)
               	movl	0x2b(%rsp), %ecx
               	andl	$0xf00000ff, %ecx       # imm = 0xF00000FF
               	orl	$0x14100, %ecx          # imm = 0x14100
               	movl	%ecx, 0x2b(%rsp)
               	movq	0x20(%rsp), %rcx
               	movabsq	$0x27bdffe23c0079a, %r11 # imm = 0x27BDFFE23C0079A
               	xorq	%r11, %rcx
               	movq	0x27(%rsp), %rdx
               	movabsq	$0x1410016a20002, %r11  # imm = 0x1410016A20002
               	xorq	%r11, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x38, %rsp
               	retq
               	movw	%ax, 0x28(%rsp)
               	movq	$0x1, 0x20(%rsp)
               	movl	0x21(%rsp), %ecx
               	andl	$0xc0000000, %ecx       # imm = 0xC0000000
               	orl	$0x3fffffff, %ecx       # imm = 0x3FFFFFFF
               	movl	%ecx, 0x21(%rsp)
               	movq	0x22(%rsp), %rcx
               	movabsq	$-0xfffffffc00001, %r11 # imm = 0xFFF00000003FFFFF
               	andq	%r11, %rcx
               	movabsq	$0xaaaaaaa800000, %r11  # imm = 0xAAAAAAA800000
               	orq	%r11, %rcx
               	movq	%rcx, 0x22(%rsp)
               	movq	0x20(%rsp), %rcx
               	movabsq	$-0x55555540000000ff, %rdx # imm = 0xAAAAAABFFFFFFF01
               	xorq	%rcx, %rdx
               	movzwq	0x28(%rsp), %rcx
               	xorq	$0xa, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$-0x55555540000000ff, %rdx # imm = 0xAAAAAABFFFFFFF01
               	xorq	%rcx, %rdx
               	movzwq	<rip>, %rcx # <addr>
               	xorq	$0xa, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movl	0x21(%rsp), %ecx
               	shlq	$0x22, %rcx
               	sarq	$0x22, %rcx
               	cmpl	$-0x1, %ecx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	sarq	$0x16, %rcx
               	shlq	$0x22, %rcx
               	sarq	$0x22, %rcx
               	cmpl	$0xeaaaaaaa, %ecx       # imm = 0xEAAAAAAA
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x1, 0x28(%rsp)
               	movzwq	0x29(%rsp), %rcx
               	andl	$0xffff8000, %ecx       # imm = 0xFFFF8000
               	orl	$0x7ffe, %ecx           # imm = 0x7FFE
               	movw	%cx, 0x29(%rsp)
               	movb	$0x3, 0x2b(%rsp)
               	cmpl	$0x37ffe01, 0x28(%rsp)  # imm = 0x37FFE01
               	jne	<addr>
               	shlq	$0x31, %rcx
               	sarq	$0x31, %rcx
               	cmpl	$-0x2, %ecx
               	jne	<addr>
               	movl	%eax, 0x28(%rsp)
               	movq	$0x1, 0x20(%rsp)
               	movq	0x21(%rsp), %rcx
               	movabsq	$-0x1000000000000000, %r11 # imm = 0xF000000000000000
               	andq	%r11, %rcx
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	orq	%r11, %rcx
               	movq	%rcx, 0x21(%rsp)
               	movb	$0x2, 0x29(%rsp)
               	movq	0x20(%rsp), %rdx
               	xorq	$-0xff, %rdx
               	movl	0x28(%rsp), %esi
               	xorq	$0x200, %rsi            # imm = 0x200
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	shlq	$0x4, %rcx
               	sarq	$0x4, %rcx
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	%eax, 0x8(%rsp)
               	movl	%eax, 0x18(%rsp)
               	movabsq	$0x3fffffff00000001, %rcx # imm = 0x3FFFFFFF00000001
               	movq	$0x1, 0x10(%rsp)
               	movq	$0x1, (%rsp)
               	movl	$0x3fffffff, %edx       # imm = 0x3FFFFFFF
               	movq	%rcx, 0x20(%rsp)
               	movl	0x11(%rsp), %ecx
               	andl	$0xc0000000, %ecx       # imm = 0xC0000000
               	orl	%edx, %ecx
               	movl	%ecx, 0x11(%rsp)
               	movl	0x1(%rsp), %ecx
               	andl	$0xc0000000, %ecx       # imm = 0xC0000000
               	orl	%edx, %ecx
               	movl	%ecx, 0x1(%rsp)
               	movl	$0x2aaaaaaa, 0x28(%rsp) # imm = 0x2AAAAAAA
               	movq	0x14(%rsp), %rcx
               	movabsq	$-0xfffffffc1, %r11     # imm = 0xFFFFFFF00000003F
               	andq	%r11, %rcx
               	movabsq	$0xaaaaaaa80, %rdx      # imm = 0xAAAAAAA80
               	orq	%rdx, %rcx
               	movq	%rcx, 0x14(%rsp)
               	movq	0x4(%rsp), %rsi
               	movabsq	$-0xfffffffc1, %r11     # imm = 0xFFFFFFF00000003F
               	andq	%r11, %rsi
               	orq	%rdx, %rsi
               	movq	%rsi, 0x4(%rsp)
               	movq	(%rsp), %rdx
               	movabsq	$-0x55555540000000ff, %rsi # imm = 0xAAAAAABFFFFFFF01
               	xorq	%rdx, %rsi
               	movl	0x8(%rsp), %edx
               	xorq	$0xa, %rdx
               	orq	%rdx, %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	movq	0x10(%rsp), %rdx
               	movabsq	$-0x55555540000000ff, %rsi # imm = 0xAAAAAABFFFFFFF01
               	xorq	%rdx, %rsi
               	movl	0x18(%rsp), %edx
               	xorq	$0xa, %rdx
               	orq	%rdx, %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	movq	0x20(%rsp), %rdx
               	movabsq	$0x3fffffff00000001, %r11 # imm = 0x3FFFFFFF00000001
               	xorq	%r11, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x1(%rsp), %edx
               	shlq	$0x22, %rdx
               	sarq	$0x22, %rdx
               	cmpl	$-0x1, %edx
               	jne	<addr>
               	sarq	$0x6, %rcx
               	shlq	$0x22, %rcx
               	sarq	$0x22, %rcx
               	cmpl	$0xeaaaaaaa, %ecx       # imm = 0xEAAAAAAA
               	jne	<addr>
               	movzwq	<rip>, %rcx # <addr>
               	shlq	$0x31, %rcx
               	sarq	$0x31, %rcx
               	cmpl	$0x6a, %ecx
               	jne	<addr>
               	movzwq	<rip>, %rcx # <addr>
               	shlq	$0x31, %rcx
               	sarq	$0x31, %rcx
               	cmpl	$-0x1, %ecx
               	jne	<addr>
               	movzwq	<rip>, %rcx # <addr>
               	shlq	$0x31, %rcx
               	sarq	$0x31, %rcx
               	cmpl	$0x5, %ecx
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x38, %rsp
               	retq
               	movzwq	<rip>, %rcx # <addr>
               	movzbq	<rip>, %rdx # <addr>
               	shll	$0x10, %edx
               	orl	%edx, %ecx
               	shlq	$0x2a, %rcx
               	sarq	$0x2a, %rcx
               	cmpl	$0xfff0bdc0, %ecx       # imm = 0xFFF0BDC0
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x38, %rsp
               	retq
               	movzwq	<rip>, %rcx # <addr>
               	shlq	$0x31, %rcx
               	sarq	$0x31, %rcx
               	cmpl	$-0x3, %ecx
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x38, %rsp
               	retq
               	movzwq	<rip>, %rcx # <addr>
               	cmpl	$0x7ffd, %ecx           # imm = 0x7FFD
               	jne	<addr>
               	shlq	$0x31, %rcx
               	sarq	$0x31, %rcx
               	cmpl	$-0x3, %ecx
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x38, %rsp
               	retq
               	addq	$0x38, %rsp
               	retq
               	movl	$0x11, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0xf, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0xe, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x38, %rsp
               	retq
