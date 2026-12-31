
packed_bitfield_bounds.x64:	file format elf64-x86-64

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
               	movl	$0x1e, %edi
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rcx, %rsi
               	shlq	%rsi
               	movq	%rcx, 0x8(%rsp)
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rdx
               	movq	0x8(%rsp), %rcx
               	cmpq	$-0x1, %rdx
               	je	<addr>
               	leaq	(%rdx,%rcx), %rdi
               	movq	%rcx, 0x8(%rsp)
               	movq	%rdx, (%rsp)
               	movq	%rcx, %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x8(%rsp), %rcx
               	movq	(%rsp), %rdx
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	(%rdx,%rcx), %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	$-0x1, -0x10(%rax)
               	movl	$0xffffffff, -0x8(%rax) # imm = 0xFFFFFFFF
               	movw	$0xffff, -0x4(%rax)     # imm = 0xFFFF
               	movb	$-0x1, -0x2(%rax)
               	movzwq	-0x3(%rax), %rcx
               	orq	$0xff0000, %rcx         # imm = 0xFF0000
               	andq	$-0x400000, %rcx        # imm = 0xFFC00000
               	orq	$0x3ffffb, %rcx         # imm = 0x3FFFFB
               	movq	%rcx, %rsi
               	shrq	$0x10, %rsi
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	movl	%esi, %edx
               	shll	$0x10, %edx
               	orl	%ecx, %edx
               	shlq	$0x2a, %rdx
               	sarq	$0x2a, %rdx
               	addl	$0x7, %edx
               	andq	$0x3fffff, %rdx         # imm = 0x3FFFFF
               	shlq	$0x10, %rsi
               	orq	%rsi, %rcx
               	andq	$-0x400000, %rcx        # imm = 0xFFC00000
               	orq	%rdx, %rcx
               	movw	%cx, -0x3(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, -0x1(%rax)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movl	%edx, %esi
               	shll	$0x10, %esi
               	orl	%esi, %ecx
               	shlq	$0x2a, %rcx
               	sarq	$0x2a, %rcx
               	cmpl	$0x2, %ecx
               	jne	<addr>
               	cmpl	$0xc0, %edx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movb	$-0x1, -0x3(%rax)
               	movb	$-0x1, -0x2(%rax)
               	movl	-0x5(%rax), %ecx
               	movabsq	$0xff00000000, %r11     # imm = 0xFF00000000
               	orq	%r11, %rcx
               	movabsq	$-0x1000000000, %r11    # imm = 0xFFFFFFF000000000
               	andq	%r11, %rcx
               	movabsq	$0xedcba9877, %rdx      # imm = 0xEDCBA9877
               	orq	%rcx, %rdx
               	movl	%edx, -0x5(%rax)
               	movq	%rdx, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x1(%rax)
               	movl	%edx, %esi
               	movq	%rcx, %rdx
               	shlq	$0x20, %rdx
               	orq	%rsi, %rdx
               	shlq	$0x1c, %rdx
               	sarq	$0x1c, %rdx
               	movabsq	$-0x123456789, %r11     # imm = 0xFFFFFFFEDCBA9877
               	cmpq	%r11, %rdx
               	jne	<addr>
               	cmpl	$0xfe, %ecx
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movabsq	$-0x1000000000, %rcx    # imm = 0xFFFFFFF000000000
               	andq	%rsi, %rcx
               	orq	$0x5, %rcx
               	movl	%ecx, -0x5(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	movb	%dl, -0x1(%rax)
               	movl	%ecx, %ecx
               	movq	%rdx, %rsi
               	shlq	$0x20, %rsi
               	orq	%rsi, %rcx
               	shlq	$0x1c, %rcx
               	sarq	$0x1c, %rcx
               	cmpq	$0x5, %rcx
               	jne	<addr>
               	cmpl	$0xf0, %edx
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movb	$-0x1, -0x5(%rax)
               	movl	$0xffffffff, -0x4(%rax) # imm = 0xFFFFFFFF
               	movl	-0x6(%rax), %edx
               	movzwq	-0x2(%rax), %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movabsq	$-0x100000000000, %rcx  # imm = 0xFFFFF00000000000
               	andq	%rdx, %rcx
               	movabsq	$0x7ffffffffff, %r11    # imm = 0x7FFFFFFFFFF
               	orq	%r11, %rcx
               	shrq	$0x20, %rcx
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	movq	%rcx, %rdx
               	shlq	$0x20, %rdx
               	orq	%rsi, %rdx
               	shlq	$0x14, %rdx
               	sarq	$0x14, %rdx
               	decq	%rdx
               	movabsq	$0xfffffffffff, %r11    # imm = 0xFFFFFFFFFFF
               	andq	%r11, %rdx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movabsq	$-0x100000000000, %rcx  # imm = 0xFFFFF00000000000
               	andq	%rsi, %rcx
               	orq	%rdx, %rcx
               	movl	%ecx, -0x6(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	movw	%dx, -0x2(%rax)
               	movl	%ecx, %ecx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	shlq	$0x14, %rcx
               	sarq	$0x14, %rcx
               	movabsq	$0x7fffffffffe, %r11    # imm = 0x7FFFFFFFFFE
               	cmpq	%r11, %rcx
               	jne	<addr>
               	cmpb	$-0x9, -0x1(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movw	$0xffff, -0x6(%rax)     # imm = 0xFFFF
               	movw	$0xffff, -0x4(%rax)     # imm = 0xFFFF
               	movb	$-0x1, -0x2(%rax)
               	movl	-0x7(%rax), %edx
               	movzwq	-0x3(%rax), %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movabsq	$0xff000000000000, %rcx # imm = 0xFF000000000000
               	orq	%rdx, %rcx
               	movabsq	$-0x10000000000000, %r11 # imm = 0xFFF0000000000000
               	andq	%r11, %rcx
               	movabsq	$0xfffffffffffff, %rdx  # imm = 0xFFFFFFFFFFFFF
               	orq	%rcx, %rdx
               	movq	%rdx, %rsi
               	shrq	$0x20, %rsi
               	shrq	$0x30, %rdx
               	movl	$0xffffffff, %edi       # imm = 0xFFFFFFFF
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movq	%rsi, %rcx
               	shlq	$0x20, %rcx
               	orq	%rdi, %rcx
               	movq	%rdx, %r8
               	shlq	$0x30, %r8
               	orq	%r8, %rcx
               	shlq	$0xc, %rcx
               	sarq	$0xc, %rcx
               	xorq	$0x5, %rcx
               	movabsq	$0xfffffffffffff, %r8   # imm = 0xFFFFFFFFFFFFF
               	andq	%rcx, %r8
               	shlq	$0x20, %rsi
               	orq	%rsi, %rdi
               	shlq	$0x30, %rdx
               	orq	%rdx, %rdi
               	movabsq	$-0x10000000000000, %rcx # imm = 0xFFF0000000000000
               	andq	%rdi, %rcx
               	orq	%r8, %rcx
               	movl	%ecx, -0x7(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	movw	%dx, -0x3(%rax)
               	movq	%rcx, %rsi
               	shrq	$0x30, %rsi
               	movb	%sil, -0x1(%rax)
               	movl	%ecx, %edi
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movq	%rdx, %rcx
               	shlq	$0x20, %rcx
               	orq	%rdi, %rcx
               	movq	%rsi, %r8
               	shlq	$0x30, %r8
               	orq	%r8, %rcx
               	shlq	$0xc, %rcx
               	sarq	$0xc, %rcx
               	cmpq	$-0x6, %rcx
               	jne	<addr>
               	cmpl	$0xff, %esi
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	shlq	$0x20, %rdx
               	orq	%rdx, %rdi
               	shlq	$0x30, %rsi
               	orq	%rsi, %rdi
               	movabsq	$-0x10000000000000, %rcx # imm = 0xFFF0000000000000
               	andq	%rdi, %rcx
               	movl	%ecx, -0x7(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	movw	%dx, -0x3(%rax)
               	movq	%rcx, %rsi
               	shrq	$0x30, %rsi
               	movb	%sil, -0x1(%rax)
               	movl	%ecx, %ecx
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rsi, %rdx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shlq	$0xc, %rcx
               	sarq	$0xc, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpl	$0xf0, %esi
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%esi, %esi
               	movq	$0x0, -0x10(%rax)
               	movl	$0x0, -0x8(%rax)
               	movb	%sil, -0x4(%rax)
               	movb	%sil, -0x2(%rax)
               	movb	$0x9, -0x3(%rax)
               	movzwq	-0x3(%rax), %rcx
               	andl	$0xff00000f, %ecx       # imm = 0xFF00000F
               	orl	$0xedcbb0, %ecx         # imm = 0xEDCBB0
               	movw	%cx, -0x3(%rax)
               	movb	$-0x13, -0x1(%rax)
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	movq	%rcx, %rdx
               	orq	$0xed0000, %rdx         # imm = 0xED0000
               	sarq	$0x4, %rdx
               	shlq	$0x2c, %rdx
               	sarq	$0x2c, %rdx
               	cmpl	$0xfffedcbb, %edx       # imm = 0xFFFEDCBB
               	jne	<addr>
               	movzbq	-0x3(%rax), %rdx
               	andl	$0xf, %edx
               	cmpl	$0x9, %edx
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rcx, %rdx
               	orq	$0xed0000, %rdx         # imm = 0xED0000
               	sarq	$0x4, %rdx
               	shlq	$0x2c, %rdx
               	sarq	$0x2c, %rdx
               	incl	%edx
               	andq	$0xfffff, %rdx          # imm = 0xFFFFF
               	orq	$0xed0000, %rcx         # imm = 0xED0000
               	andq	$-0xfffff1, %rcx        # imm = 0xFF00000F
               	shlq	$0x4, %rdx
               	orq	%rdx, %rcx
               	movw	%cx, -0x3(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, -0x1(%rax)
               	andq	$0xffff, %rcx           # imm = 0xFFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	sarq	$0x4, %rcx
               	shlq	$0x2c, %rcx
               	sarq	$0x2c, %rcx
               	cmpl	$0xfffedcbc, %ecx       # imm = 0xFFFEDCBC
               	jne	<addr>
               	movzbq	-0x3(%rax), %rcx
               	andl	$0xf, %ecx
               	cmpl	$0x9, %ecx
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x1, -0x10(%rax)
               	movl	$0xffffffff, -0x8(%rax) # imm = 0xFFFFFFFF
               	movw	$0xffff, -0x4(%rax)     # imm = 0xFFFF
               	movb	$-0x1, -0x2(%rax)
               	movzwq	-0x3(%rax), %rcx
               	orq	$0xff0000, %rcx         # imm = 0xFF0000
               	andq	$-0x800000, %rcx        # imm = 0xFF800000
               	orq	$0x2aaaaa, %rcx         # imm = 0x2AAAAA
               	movw	%cx, -0x3(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, -0x1(%rax)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movl	%edx, %edi
               	shll	$0x10, %edi
               	orl	%edi, %ecx
               	andl	$0x7fffff, %ecx         # imm = 0x7FFFFF
               	cmpl	$0x2aaaaa, %ecx         # imm = 0x2AAAAA
               	jne	<addr>
               	cmpl	$0xaa, %edx
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x0, -0x10(%rax)
               	movw	$0x5a00, -0x8(%rax)     # imm = 0x5A00
               	movl	$0xba987654, -0x6(%rax) # imm = 0xBA987654
               	movw	$0xfedc, -0x2(%rax)     # imm = 0xFEDC
               	cmpb	$-0x2, -0x1(%rax)
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xcba98765, -0x6(%rax) # imm = 0xCBA98765
               	movw	$0xfed, -0x2(%rax)      # imm = 0xFED
               	movq	$-0x1, -0x20(%rax)
               	movq	$-0x1, -0x18(%rax)
               	movw	$0xffff, -0x10(%rax)    # imm = 0xFFFF
               	movb	$-0x1, -0x5(%rax)
               	movw	$0xffff, -0x4(%rax)     # imm = 0xFFFF
               	movb	$-0x1, -0x2(%rax)
               	movb	$0x3, -0xe(%rax)
               	movl	-0x5(%rax), %ecx
               	movabsq	$0xff00000000, %r11     # imm = 0xFF00000000
               	orq	%r11, %rcx
               	movabsq	$-0x1000000000, %r11    # imm = 0xFFFFFFF000000000
               	andq	%r11, %rcx
               	movabsq	$0x123456789, %r11      # imm = 0x123456789
               	orq	%r11, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	movl	%ecx, %edi
               	movq	%rdx, %rcx
               	shlq	$0x20, %rcx
               	orq	%rdi, %rcx
               	shlq	$0x1c, %rcx
               	orq	$0xfedcba9, %rcx        # imm = 0xFEDCBA9
               	sarq	$0x1c, %rcx
               	movabsq	$-0x123456789abcdef, %r8 # imm = 0xFEDCBA9876543211
               	movabsq	$0xfffffffff, %r9       # imm = 0xFFFFFFFFF
               	andq	%rcx, %r9
               	shlq	$0x20, %rdx
               	orq	%rdx, %rdi
               	movabsq	$-0x1000000000, %rcx    # imm = 0xFFFFFFF000000000
               	andq	%rdi, %rcx
               	orq	%r9, %rcx
               	movq	%r8, -0xd(%rax)
               	movl	%ecx, -0x5(%rax)
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	movb	%dl, -0x1(%rax)
               	movl	%ecx, %edi
               	movq	%rdx, %rcx
               	shlq	$0x20, %rcx
               	orq	%rdi, %rcx
               	shlq	$0x1c, %rcx
               	orq	$0xfedcba9, %rcx        # imm = 0xFEDCBA9
               	movq	%rcx, %r8
               	sarq	$0x1c, %r8
               	shlq	$0x24, %rcx
               	movabsq	$0x876543211, %r11      # imm = 0x876543211
               	orq	%r11, %rcx
               	movabsq	$-0x123456789abcdef, %r11 # imm = 0xFEDCBA9876543211
               	xorq	%r11, %rcx
               	movabsq	$0x123456789, %r11      # imm = 0x123456789
               	xorq	%r11, %r8
               	orq	%r8, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpl	$0xf1, %edx
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x18, %rsp
               	retq
               	shlq	$0x20, %rdx
               	orq	%rdx, %rdi
               	movabsq	$-0x1000000000, %rcx    # imm = 0xFFFFFFF000000000
               	andq	%rdi, %rcx
               	movabsq	$0xfffffffff, %r11      # imm = 0xFFFFFFFFF
               	orq	%r11, %rcx
               	movq	$-0x2, -0xd(%rax)
               	movl	%ecx, -0x5(%rax)
               	shrq	$0x20, %rcx
               	movb	%cl, -0x1(%rax)
               	movq	%rcx, %rdx
               	shlq	$0x20, %rdx
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	orq	%r11, %rdx
               	shlq	$0x1c, %rdx
               	orq	$0xfffffff, %rdx        # imm = 0xFFFFFFF
               	sarq	$0x1c, %rdx
               	notq	%rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	cmpl	$0xff, %ecx
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x0, -0x20(%rax)
               	movq	$0x0, -0x18(%rax)
               	movl	$0x0, -0x10(%rax)
               	movw	$0x0, -0xc(%rax)
               	movb	%sil, -0xa(%rax)
               	movl	$0x0, -0x8(%rax)
               	movw	$0x0, -0x4(%rax)
               	movb	%sil, -0x2(%rax)
               	movb	$0x1, -0x9(%rax)
               	movq	-0x9(%rax), %rcx
               	andq	$0x1, %rcx
               	movabsq	$0x2468acf13579bde, %r11 # imm = 0x2468ACF13579BDE
               	orq	%r11, %rcx
               	movq	%rcx, -0x9(%rax)
               	movb	$-0x55, -0x1(%rax)
               	movq	%rcx, %rdx
               	shrq	%rdx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	orq	%r11, %rdx
               	movabsq	$-0x7edcba9876543211, %r11 # imm = 0x8123456789ABCDEF
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movzbq	-0x9(%rax), %rdx
               	andl	$0x1, %edx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	%rdx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	orq	%r11, %rdx
               	cmpq	$-0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	%rdx
               	andq	$0x1, %rcx
               	orq	%rdx, %rcx
               	movq	%rcx, -0x9(%rax)
               	movb	$-0x56, -0x1(%rax)
               	shrq	%rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	movzbq	-0x9(%rax), %rcx
               	andl	$0x1, %ecx
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	movb	$0x1, -0x11(%rax)
               	movq	-0x11(%rax), %rcx
               	andq	$0x1, %rcx
               	movabsq	$-0x2468acf13579be0, %rdx # imm = 0xFDB97530ECA86420
               	orq	%rcx, %rdx
               	movq	%rdx, %rcx
               	shrq	%rcx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	orq	%r11, %rcx
               	leaq	0x1(%rcx), %r8
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	addq	%r11, %rcx
               	movq	%r8, %r9
               	shlq	%r9
               	movq	%rcx, %rdi
               	shlq	%rdi
               	shrq	$0x3f, %r8
               	orq	%r8, %rdi
               	andq	$0x1, %rdx
               	orq	%r9, %rdx
               	orq	%rsi, %rdi
               	movq	%rdx, -0x11(%rax)
               	movq	%rdi, -0x9(%rax)
               	shrq	$0x3f, %rcx
               	orq	$0x54, %rcx
               	movb	%cl, -0x1(%rax)
               	movq	%rdi, %r8
               	shrq	%r8
               	shrq	%rdx
               	shlq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	movq	%rcx, %rdi
               	shlq	$0x3f, %rdi
               	orq	%rdi, %r8
               	movabsq	$-0x123456789abcdef, %r11 # imm = 0xFEDCBA9876543211
               	xorq	%r11, %rdx
               	movabsq	$0x123456789abcdef, %rdi # imm = 0x123456789ABCDEF
               	xorq	%r8, %rdi
               	orq	%rdi, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movzbq	-0x11(%rax), %rdx
               	andl	$0x1, %edx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movq	%rcx, %rdx
               	sarq	%rdx
               	cmpl	$0x2a, %edx
               	jne	<addr>
               	cmpl	$0x54, %ecx
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	-0x11(%rax), %rdx
               	andq	$0x1, %rdx
               	orq	$-0x2, %rdx
               	movq	%rdx, -0x11(%rax)
               	movq	$-0x1, -0x9(%rax)
               	andq	$-0x2, %rcx
               	orq	$0x1, %rcx
               	movb	%cl, -0x1(%rax)
               	shrq	%rdx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	orq	%r11, %rdx
               	movq	%rcx, %rdi
               	shlq	$0x3f, %rdi
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	orq	%r11, %rdi
               	notq	%rdx
               	notq	%rdi
               	orq	%rdi, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movzbq	-0x11(%rax), %rax
               	andl	$0x1, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movq	%rcx, %rax
               	sarq	%rax
               	cmpl	$0x2a, %eax
               	jne	<addr>
               	cmpl	$0x55, %ecx
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rsi, %rax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x11, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x10, %eax
               	addq	$0x18, %rsp
               	retq
